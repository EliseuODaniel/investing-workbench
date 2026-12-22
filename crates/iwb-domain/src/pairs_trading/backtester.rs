//! Walk-forward cointegration pairs-trading backtester.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use chrono::NaiveDate;

use super::models::{
    AdjustedOhlcvBar, BorrowOverride, ClosedPairTrade, EquityPoint, OhlcvBar, OpenPairPosition,
    OrderAction, PairSelection, PairsBacktestResult, PairsTradingConfig, PendingOrder,
    PortfolioConstruction, RegimeFilter, SpreadDirection, UniverseAsset,
};
use super::statistics::{
    apply_split_adjustment, compute_zscore, estimate_pair_stability,
    estimate_short_borrow_profile, evaluate_pair_orientations, fit_ols, median, pct_change,
    sample_std, PairOrientation, ShortBorrowParams, ShortBorrowProfile,
};

#[derive(Debug, Clone)]
struct EntryPlan {
    allocation_pct: f64,
    long_notional: f64,
    short_notional: f64,
    long_ticker: String,
    short_ticker: String,
    margin_haircut: f64,
    short_borrow_rate_annual: f64,
    short_borrow_source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockedReason {
    PortfolioCap,
    SectorCap,
}

#[derive(Debug, Clone, Copy)]
enum PriceField {
    OpenSa,
    CloseSa,
}

/// Walk-forward cointegration pairs-trading backtester matching the Python reference engine.
pub struct CointegrationPairsBacktester {
    data_by_ticker: BTreeMap<String, BTreeMap<NaiveDate, AdjustedOhlcvBar>>,
    sector_map: HashMap<String, String>,
    config: PairsTradingConfig,
    borrow_overrides: HashMap<String, BorrowOverride>,
    selic_daily_rates: Option<BTreeMap<NaiveDate, f64>>,
    common_index: Vec<NaiveDate>,
    regime_ok: Option<BTreeMap<NaiveDate, bool>>,
}

impl CointegrationPairsBacktester {
    /// Construct a backtester from raw OHLCV bars per ticker and sector mappings.
    pub fn new(
        data_by_ticker: HashMap<String, Vec<OhlcvBar>>,
        sector_map: HashMap<String, String>,
        config: PairsTradingConfig,
    ) -> Self {
        Self::with_options(data_by_ticker, sector_map, config, None, HashMap::new(), None)
    }

    /// Construct a backtester with optional regime benchmark, borrow overrides, and daily SELIC rates.
    pub fn with_options(
        data_by_ticker: HashMap<String, Vec<OhlcvBar>>,
        sector_map: HashMap<String, String>,
        config: PairsTradingConfig,
        benchmark_data: Option<Vec<OhlcvBar>>,
        borrow_overrides: HashMap<String, BorrowOverride>,
        selic_daily_rates: Option<BTreeMap<NaiveDate, f64>>,
    ) -> Self {
        let adjusted_data: BTreeMap<String, BTreeMap<NaiveDate, AdjustedOhlcvBar>> = data_by_ticker
            .into_iter()
            .map(|(ticker, mut bars)| {
                bars.sort_by_key(|b| b.date);
                let adj = apply_split_adjustment(&bars);
                let map = adj.into_iter().map(|b| (b.date, b)).collect();
                (ticker, map)
            })
            .collect();

        let regime_benchmark = benchmark_data.map(|mut bars| {
            bars.sort_by_key(|b| b.date);
            apply_split_adjustment(&bars)
                .into_iter()
                .map(|b| (b.date, b))
                .collect::<BTreeMap<NaiveDate, AdjustedOhlcvBar>>()
        });

        let common_index = Self::build_common_index(&adjusted_data, &regime_benchmark, &config);
        let regime_ok = Self::build_regime_filter(&common_index, &regime_benchmark, &config);

        Self {
            data_by_ticker: adjusted_data,
            sector_map,
            config,
            borrow_overrides,
            selic_daily_rates,
            common_index,
            regime_ok,
        }
    }

    /// Return the sorted common trading calendar across all assets.
    pub fn common_index(&self) -> &[NaiveDate] {
        &self.common_index
    }

    /// Return the active configuration.
    pub fn config(&self) -> &PairsTradingConfig {
        &self.config
    }

    /// Access split-adjusted bars by ticker.
    pub fn adjusted_data(&self) -> &BTreeMap<String, BTreeMap<NaiveDate, AdjustedOhlcvBar>> {
        &self.data_by_ticker
    }

    fn build_common_index(
        data_by_ticker: &BTreeMap<String, BTreeMap<NaiveDate, AdjustedOhlcvBar>>,
        regime_benchmark: &Option<BTreeMap<NaiveDate, AdjustedOhlcvBar>>,
        config: &PairsTradingConfig,
    ) -> Vec<NaiveDate> {
        let mut iter = data_by_ticker.values();
        let Some(first) = iter.next() else {
            return Vec::new();
        };
        let mut common: BTreeSet<NaiveDate> = first.keys().copied().collect();
        for map in iter {
            common.retain(|d| map.contains_key(d));
        }
        if config.regime_filter != RegimeFilter::None {
            if let Some(bench) = regime_benchmark {
                common.retain(|d| bench.contains_key(d));
            }
        }
        common.into_iter().collect()
    }

    fn build_regime_filter(
        common_index: &[NaiveDate],
        regime_benchmark: &Option<BTreeMap<NaiveDate, AdjustedOhlcvBar>>,
        config: &PairsTradingConfig,
    ) -> Option<BTreeMap<NaiveDate, bool>> {
        if config.regime_filter == RegimeFilter::None {
            return None;
        }
        let bench = regime_benchmark.as_ref()?;
        if common_index.is_empty() {
            return Some(BTreeMap::new());
        }

        // Align close series with forward-fill.
        let mut aligned = Vec::with_capacity(common_index.len());
        let mut last = f64::NAN;
        for &d in common_index {
            if let Some(bar) = bench.get(&d) {
                let c = if bar.adj_close.is_finite() {
                    bar.adj_close
                } else {
                    bar.close_sa
                };
                last = c;
            }
            aligned.push(last);
        }

        let n = aligned.len();
        let mut returns = vec![f64::NAN; n];
        for i in 1..n {
            if aligned[i - 1].is_finite() && aligned[i - 1] != 0.0 && aligned[i].is_finite() {
                returns[i] = (aligned[i] / aligned[i - 1]) - 1.0;
            }
        }

        let mut realized_vol = vec![f64::NAN; n];
        let vw = config.regime_vol_window;
        if vw >= 2 {
            for i in (vw - 1)..n {
                let slice = &returns[i + 1 - vw..=i];
                if slice.iter().all(|v| v.is_finite()) {
                    realized_vol[i] = sample_std(slice) * 252.0_f64.sqrt();
                }
            }
        }

        let min_periods = config
            .regime_vol_lookback
            .min((config.regime_vol_window * 2).max(60));
        let mut result = BTreeMap::new();
        for (i, &d) in common_index.iter().enumerate() {
            let ma_ok = if i + 1 >= config.regime_ma_window && config.regime_ma_window > 0 {
                let slice = &aligned[i + 1 - config.regime_ma_window..=i];
                let mean = slice.iter().sum::<f64>() / (slice.len() as f64);
                if mean.is_finite() && mean != 0.0 {
                    ((aligned[i] / mean) - 1.0).abs() <= config.regime_max_deviation
                } else {
                    false
                }
            } else {
                false
            };

            let vol_ok = if realized_vol[i].is_finite() {
                let start = i.saturating_sub(config.regime_vol_lookback.saturating_sub(1));
                let mut window_vols: Vec<f64> = realized_vol[start..=i]
                    .iter()
                    .copied()
                    .filter(|v| v.is_finite())
                    .collect();
                if window_vols.len() >= min_periods {
                    window_vols.sort_by(|a, b| a.total_cmp(b));
                    let q = linear_quantile(&window_vols, config.regime_vol_quantile);
                    realized_vol[i] <= q
                } else {
                    false
                }
            } else {
                false
            };

            result.insert(d, ma_ok && vol_ok);
        }
        Some(result)
    }

    fn estimate_borrow_profile(&self, ticker: &str, dates: &[NaiveDate]) -> ShortBorrowProfile {
        let bars = &self.data_by_ticker[ticker];
        let mut closes = Vec::with_capacity(dates.len());
        let mut volumes = Vec::with_capacity(dates.len());
        for &d in dates {
            if let Some(b) = bars.get(&d) {
                closes.push(b.close_sa);
                volumes.push(b.volume);
            }
        }
        let profile = estimate_short_borrow_profile(
            &closes,
            &volumes,
            ShortBorrowParams {
                min_median_notional_brl: self.config.min_median_notional_brl,
                min_price: self.config.min_price,
                base_rate_annual: self.config.proxy_borrow_base_rate_annual,
                max_rate_annual: self.config.proxy_borrow_max_rate_annual,
                min_short_score: self.config.proxy_min_short_score,
                vol_floor: self.config.proxy_borrow_vol_floor,
                vol_cap: self.config.proxy_borrow_vol_cap,
                liquidity_span_multiple: 25.0,
            },
        );

        match self.borrow_overrides.get(ticker) {
            None => {
                if self.config.use_proxy_short_borrow {
                    profile
                } else {
                    ShortBorrowProfile {
                        borrow_rate_annual: self.config.short_borrow_rate_annual,
                        margin_haircut: self.config.short_margin_haircut,
                        source: "flat_rate".to_string(),
                        ..profile
                    }
                }
            }
            Some(ov) => ShortBorrowProfile {
                borrow_rate_annual: ov.borrow_rate_annual.unwrap_or(profile.borrow_rate_annual),
                short_eligible: ov.short_eligible.unwrap_or(profile.short_eligible),
                margin_haircut: ov.margin_haircut.unwrap_or(self.config.short_margin_haircut),
                source: ov.source.clone(),
                ..profile
            },
        }
    }

    fn borrow_profiles_for_index(
        &self,
        dates: &[NaiveDate],
    ) -> HashMap<String, ShortBorrowProfile> {
        self.data_by_ticker
            .keys()
            .map(|t| (t.clone(), self.estimate_borrow_profile(t, dates)))
            .collect()
    }

    fn borrow_constraint_active(&self, ticker: &str) -> bool {
        self.config.use_proxy_short_borrow
            || self
                .borrow_overrides
                .get(ticker)
                .is_some_and(|ov| ov.short_eligible.is_some())
    }

    /// Build diagnostic universe summary across `common_index`.
    pub fn build_universe(&self) -> Vec<UniverseAsset> {
        if self.common_index.is_empty() {
            return Vec::new();
        }
        let borrow_profiles = self.borrow_profiles_for_index(&self.common_index);
        let mut assets = Vec::with_capacity(self.data_by_ticker.len());
        let start = *self.common_index.first().unwrap();
        let end = *self.common_index.last().unwrap();

        for (ticker, bars) in &self.data_by_ticker {
            let mut notionals = Vec::with_capacity(self.common_index.len());
            let mut min_close = f64::INFINITY;
            let mut max_close = f64::NEG_INFINITY;
            let mut rows = 0_usize;

            for &d in &self.common_index {
                if let Some(b) = bars.get(&d) {
                    rows += 1;
                    notionals.push(b.close_sa * b.volume);
                    min_close = min_close.min(b.close_sa);
                    max_close = max_close.max(b.close_sa);
                }
            }

            let median_notional = median(&notionals);
            let bp = &borrow_profiles[ticker];
            let mut short_eligible = median_notional >= self.config.min_median_notional_brl;
            if self.borrow_constraint_active(ticker) {
                short_eligible = short_eligible && bp.short_eligible;
            }

            assets.push(UniverseAsset {
                ticker: ticker.clone(),
                sector_group: self
                    .sector_map
                    .get(ticker)
                    .cloned()
                    .unwrap_or_else(|| "custom".to_string()),
                rows,
                start,
                end,
                median_notional_brl: median_notional,
                min_close,
                max_close,
                short_eligible,
                borrow_proxy_rate_annual: bp.borrow_rate_annual,
                short_score: bp.short_score,
                realized_vol_annual: bp.realized_vol_annual,
                margin_haircut: bp.margin_haircut,
                borrow_source: bp.source.clone(),
            });
        }

        assets.sort_by(|a, b| {
            b.median_notional_brl
                .total_cmp(&a.median_notional_brl)
                .then_with(|| a.ticker.cmp(&b.ticker))
        });
        assets
    }

    /// Filter universe to assets meeting coverage, liquidity, price, and short-eligibility rules.
    pub fn eligible_universe(&self) -> Vec<UniverseAsset> {
        let min_rows = (self.common_index.len() as f64) * 0.98;
        self.build_universe()
            .into_iter()
            .filter(|a| {
                (a.rows as f64) >= min_rows
                    && a.median_notional_brl >= self.config.min_median_notional_brl
                    && a.min_close >= self.config.min_price
                    && a.short_eligible
                    && (!self.config.use_proxy_short_borrow
                        || a.short_score >= self.config.proxy_min_short_score)
            })
            .collect()
    }

    fn selection_windows(&self) -> Vec<(String, Vec<NaiveDate>, Vec<NaiveDate>)> {
        let mut windows = Vec::new();
        let mut cursor = self.config.formation_window;
        let mut window_number = 1_usize;
        while cursor < self.common_index.len() {
            let formation = self.common_index[cursor - self.config.formation_window..cursor].to_vec();
            let test_end = (cursor + self.config.test_window).min(self.common_index.len());
            let test = self.common_index[cursor..test_end].to_vec();
            if test.is_empty() {
                break;
            }
            windows.push((format!("window_{window_number:03}"), formation, test));
            cursor += self.config.step_window;
            window_number += 1;
        }
        windows
    }

    /// Select up to `config.max_pairs` non-overlapping pairs for a formation/test window.
    pub fn select_pairs(
        &self,
        formation_index: &[NaiveDate],
        test_index: &[NaiveDate],
        require_cointegration: bool,
    ) -> Vec<PairSelection> {
        if formation_index.is_empty() || test_index.is_empty() {
            return Vec::new();
        }
        let eligible_assets = self.eligible_universe();
        let tickers: Vec<String> = eligible_assets.into_iter().map(|a| a.ticker).collect();
        let borrow_profiles = self.borrow_profiles_for_index(formation_index);
        let mut candidates = Vec::new();

        for (left_idx, left) in tickers.iter().enumerate() {
            for right in &tickers[left_idx + 1..] {
                let left_sector = self.sector_map.get(left).map(String::as_str).unwrap_or("custom");
                let right_sector = self
                    .sector_map
                    .get(right)
                    .map(String::as_str)
                    .unwrap_or("custom");
                let same_group = left_sector == right_sector;
                if !same_group {
                    continue;
                }

                let left_profile = &borrow_profiles[left];
                let right_profile = &borrow_profiles[right];
                if (self.borrow_constraint_active(left) || self.borrow_constraint_active(right))
                    && (!left_profile.short_eligible || !right_profile.short_eligible)
                {
                    continue;
                }

                let left_series: Vec<f64> = formation_index
                    .iter()
                    .map(|d| self.data_by_ticker[left][d].close_sa)
                    .collect();
                let right_series: Vec<f64> = formation_index
                    .iter()
                    .map(|d| self.data_by_ticker[right][d].close_sa)
                    .collect();

                let (orientation, metrics) = evaluate_pair_orientations(&left_series, &right_series);
                let (y_series, x_series, y_ticker, x_ticker) = match orientation {
                    PairOrientation::Ab => (&left_series, &right_series, left, right),
                    PairOrientation::Ba => (&right_series, &left_series, right, left),
                };

                let stability = estimate_pair_stability(
                    y_series,
                    x_series,
                    self.config.max_coint_pvalue,
                    self.config.min_half_life,
                    self.config.max_half_life,
                );

                if !metrics.beta.is_finite() || metrics.beta <= 0.0 {
                    continue;
                }
                if metrics.beta.abs() < self.config.min_beta_abs
                    || metrics.beta.abs() > self.config.max_beta_abs
                {
                    continue;
                }
                if metrics.return_corr < self.config.min_return_corr
                    || metrics.level_corr < self.config.min_level_corr
                {
                    continue;
                }
                if require_cointegration && metrics.coint_pvalue > self.config.max_coint_pvalue {
                    continue;
                }
                if !metrics.half_life.is_finite()
                    || metrics.half_life < self.config.min_half_life
                    || metrics.half_life > self.config.max_half_life
                {
                    continue;
                }
                if stability.stability_score < self.config.min_stability_score
                    || stability.structural_break_risk > self.config.max_structural_break_risk
                {
                    continue;
                }

                let beta_quality = (1.0
                    - (metrics.beta.abs().max(1e-9).ln().abs()
                        / self.config.max_beta_abs.max(1.0001).ln().max(1e-9)))
                .clamp(0.0, 1.0);
                let ranking_score = ((0.30 * (1.0 - metrics.coint_pvalue.clamp(0.0, 1.0)))
                    + (0.15 * metrics.return_corr.clamp(-1.0, 1.0))
                    + (0.10 * metrics.level_corr.clamp(-1.0, 1.0))
                    + (0.30 * stability.stability_score)
                    + (0.15 * beta_quality))
                    .clamp(0.0, 1.0);

                let y_bp = &borrow_profiles[y_ticker];
                let x_bp = &borrow_profiles[x_ticker];

                candidates.push(PairSelection {
                    y_ticker: y_ticker.clone(),
                    x_ticker: x_ticker.clone(),
                    sector_group: self
                        .sector_map
                        .get(y_ticker)
                        .cloned()
                        .unwrap_or_else(|| "custom".to_string()),
                    formation_start: *formation_index.first().unwrap(),
                    formation_end: *formation_index.last().unwrap(),
                    trade_start: *test_index.first().unwrap(),
                    trade_end: *test_index.last().unwrap(),
                    return_corr: metrics.return_corr,
                    level_corr: metrics.level_corr,
                    coint_t_stat: metrics.coint_t_stat,
                    coint_pvalue: metrics.coint_pvalue,
                    adf_stat: metrics.adf_stat,
                    adf_pvalue: metrics.adf_pvalue,
                    beta: metrics.beta,
                    intercept: metrics.intercept,
                    half_life: metrics.half_life,
                    same_group,
                    y_borrow_rate_annual: y_bp.borrow_rate_annual,
                    x_borrow_rate_annual: x_bp.borrow_rate_annual,
                    y_short_score: y_bp.short_score,
                    x_short_score: x_bp.short_score,
                    y_margin_haircut: y_bp.margin_haircut,
                    x_margin_haircut: x_bp.margin_haircut,
                    y_borrow_source: y_bp.source.clone(),
                    x_borrow_source: x_bp.source.clone(),
                    stability_score: stability.stability_score,
                    structural_break_risk: stability.structural_break_risk,
                    ranking_score,
                    spread_history_seed: metrics.spread_history,
                });
            }
        }

        if require_cointegration {
            candidates.sort_by(|a, b| {
                (-a.ranking_score)
                    .total_cmp(&(-b.ranking_score))
                    .then_with(|| a.coint_pvalue.total_cmp(&b.coint_pvalue))
                    .then_with(|| a.adf_pvalue.total_cmp(&b.adf_pvalue))
                    .then_with(|| a.structural_break_risk.total_cmp(&b.structural_break_risk))
                    .then_with(|| (-a.return_corr).total_cmp(&(-b.return_corr)))
            });
        } else {
            candidates.sort_by(|a, b| {
                (-a.ranking_score)
                    .total_cmp(&(-b.ranking_score))
                    .then_with(|| (-a.return_corr).total_cmp(&(-b.return_corr)))
                    .then_with(|| a.coint_pvalue.total_cmp(&b.coint_pvalue))
                    .then_with(|| a.half_life.total_cmp(&b.half_life))
            });
        }

        let mut chosen = Vec::new();
        let mut used_assets: HashSet<String> = HashSet::new();
        for cand in candidates {
            if used_assets.contains(&cand.y_ticker) || used_assets.contains(&cand.x_ticker) {
                continue;
            }
            used_assets.insert(cand.y_ticker.clone());
            used_assets.insert(cand.x_ticker.clone());
            chosen.push(cand);
            if chosen.len() >= self.config.max_pairs {
                break;
            }
        }
        chosen
    }

    /// Execute the full walk-forward backtest simulation.
    pub fn run(&self, require_cointegration: bool) -> PairsBacktestResult {
        let mut cash = self.config.initial_capital;
        let mut cash_yield_total = 0.0;
        let mut regime_blocked_entries = 0_usize;
        let mut portfolio_cap_blocked_entries = 0_usize;
        let mut sector_cap_blocked_entries = 0_usize;

        let mut equity_records = Vec::with_capacity(self.common_index.len());
        let mut closed_trades: Vec<ClosedPairTrade> = Vec::new();
        let mut selections: Vec<PairSelection> = Vec::new();
        let mut pending_orders: Vec<PendingOrder> = Vec::new();
        let mut open_positions: Vec<OpenPairPosition> = Vec::new();
        let mut pair_histories: HashMap<String, Vec<f64>> = HashMap::new();
        let mut active_selections: Vec<PairSelection> = Vec::new();
        let mut trade_counter = 1_usize;

        let windows = self.selection_windows();
        let first_trade_date = windows
            .first()
            .and_then(|(_, _, test)| test.first().copied())
            .or_else(|| self.common_index.first().copied());

        for (calendar_idx, &date) in self.common_index.iter().enumerate() {
            if calendar_idx > 0 {
                let (new_cash, interest) = self.apply_cash_yield(date, cash, &open_positions);
                cash = new_cash;
                cash_yield_total += interest;
            }

            if calendar_idx < self.config.formation_window {
                equity_records.push(self.equity_snapshot(date, cash, &open_positions));
                continue;
            }

            if let Some((_, formation_idx, test_idx)) = windows
                .iter()
                .find(|(_, _, test)| test.first().copied() == Some(date))
            {
                let current_selections =
                    self.select_pairs(formation_idx, test_idx, require_cointegration);
                selections.extend(current_selections.iter().cloned());
                pair_histories.clear();
                for sel in &current_selections {
                    pair_histories.insert(sel.pair_label(), sel.spread_history_seed.clone());
                }
                active_selections = current_selections;
            }

            if !pending_orders.is_empty() {
                let (new_cash, newly_closed, next_counter, blocked_port, blocked_sec) = self
                    .execute_pending_orders(
                        date,
                        cash,
                        &pending_orders,
                        &mut open_positions,
                        &active_selections,
                        trade_counter,
                    );
                cash = new_cash;
                closed_trades.extend(newly_closed);
                trade_counter = next_counter;
                portfolio_cap_blocked_entries += blocked_port;
                sector_cap_blocked_entries += blocked_sec;
                pending_orders.clear();
            }

            cash = self.apply_carry_costs(date, cash, &mut open_positions);

            if !active_selections.is_empty() {
                let current_window_end = active_selections
                    .iter()
                    .map(|s| s.trade_end)
                    .max()
                    .unwrap();
                let regime_allows_entries = self.regime_allows_trading(date);

                for selection in &active_selections {
                    let pair_label = selection.pair_label();
                    let (beta, spread, zscore) =
                        self.signal_state(date, selection, &pair_histories);

                    if let Some(pos) = open_positions
                        .iter_mut()
                        .find(|p| p.pair_label == pair_label)
                    {
                        pos.holding_days += 1;
                        let exit_reason = if !regime_allows_entries
                            && self.config.regime_filter != RegimeFilter::None
                        {
                            Some("regime_filter")
                        } else if zscore.is_some_and(|z| z.abs() <= self.config.exit_zscore) {
                            Some("mean_reversion")
                        } else if zscore.is_some_and(|z| z.abs() >= self.config.stop_zscore) {
                            Some("z_stop")
                        } else if pos.holding_days >= self.config.max_holding_days {
                            Some("time_stop")
                        } else {
                            None
                        };

                        if let Some(reason) = exit_reason {
                            upsert_pending_order(
                                &mut pending_orders,
                                PendingOrder {
                                    pair_label: pair_label.clone(),
                                    action: OrderAction::Exit,
                                    signal_date: date,
                                    execute_date: date,
                                    reason: reason.to_string(),
                                    direction: None,
                                    zscore,
                                    beta_override: None,
                                },
                            );
                        }
                    } else if let Some(z) = zscore {
                        if date < current_window_end
                            && open_positions.len() < self.config.max_pairs
                            && self.assets_available(selection, &open_positions)
                        {
                            if !regime_allows_entries && z.abs() >= self.config.entry_zscore {
                                regime_blocked_entries += 1;
                            } else if z >= self.config.entry_zscore {
                                upsert_pending_order(
                                    &mut pending_orders,
                                    PendingOrder {
                                        pair_label: pair_label.clone(),
                                        action: OrderAction::Entry,
                                        signal_date: date,
                                        execute_date: date,
                                        reason: "zscore_entry".to_string(),
                                        direction: Some(SpreadDirection::ShortSpread),
                                        zscore: Some(z),
                                        beta_override: Some(beta),
                                    },
                                );
                            } else if z <= -self.config.entry_zscore {
                                upsert_pending_order(
                                    &mut pending_orders,
                                    PendingOrder {
                                        pair_label: pair_label.clone(),
                                        action: OrderAction::Entry,
                                        signal_date: date,
                                        execute_date: date,
                                        reason: "zscore_entry".to_string(),
                                        direction: Some(SpreadDirection::LongSpread),
                                        zscore: Some(z),
                                        beta_override: Some(beta),
                                    },
                                );
                            }
                        }
                    }

                    if !self.config.dynamic_beta {
                        pair_histories.entry(pair_label).or_default().push(spread);
                    }
                }

                if date == current_window_end && !open_positions.is_empty() {
                    let drained = std::mem::take(&mut open_positions);
                    for pos in drained {
                        let trade = self.close_position(date, pos, "window_rebalance", 0.0);
                        cash += trade.cash_release - trade.exit_fees;
                        closed_trades.push(trade);
                    }
                    pending_orders.clear();
                    pair_histories.clear();
                    active_selections.clear();
                }
            }

            equity_records.push(self.equity_snapshot(date, cash, &open_positions));
        }

        PairsBacktestResult {
            equity: equity_records,
            trades: closed_trades,
            selections,
            eligible_universe: self.eligible_universe(),
            common_index: self.common_index.clone(),
            first_trade_date,
            cash_yield_total,
            regime_blocked_entries,
            portfolio_cap_blocked_entries,
            sector_cap_blocked_entries,
        }
    }

    fn regime_allows_trading(&self, date: NaiveDate) -> bool {
        match &self.regime_ok {
            None => true,
            Some(map) => map.get(&date).copied().unwrap_or(false),
        }
    }

    fn bar_price(&self, ticker: &str, date: NaiveDate, field: PriceField) -> f64 {
        let bar = &self.data_by_ticker[ticker][&date];
        match field {
            PriceField::OpenSa => bar.open_sa,
            PriceField::CloseSa => bar.close_sa,
        }
    }

    fn gross_exposure_value(
        &self,
        date: NaiveDate,
        open_positions: &[OpenPairPosition],
        field: PriceField,
    ) -> f64 {
        open_positions
            .iter()
            .map(|pos| {
                let lp = self.bar_price(&pos.long_ticker, date, field);
                let sp = self.bar_price(&pos.short_ticker, date, field);
                (pos.long_shares * lp) + (pos.short_shares * sp)
            })
            .sum()
    }

    fn open_exposure_snapshot(
        &self,
        date: NaiveDate,
        open_positions: &[OpenPairPosition],
        field: PriceField,
    ) -> (f64, f64) {
        let mut gross = 0.0;
        let mut net = 0.0;
        for pos in open_positions {
            let lv = pos.long_shares * self.bar_price(&pos.long_ticker, date, field);
            let sv = pos.short_shares * self.bar_price(&pos.short_ticker, date, field);
            gross += lv + sv;
            net += lv - sv;
        }
        (gross, net)
    }

    fn cash_yield_base(
        &self,
        date: NaiveDate,
        cash: f64,
        open_positions: &[OpenPairPosition],
    ) -> f64 {
        if cash <= 0.0 {
            return 0.0;
        }
        if self.config.explicit_margin_model {
            return cash.max(0.0);
        }
        let reserved = self.gross_exposure_value(date, open_positions, PriceField::OpenSa);
        (cash - (reserved * self.config.cash_collateral_ratio)).max(0.0)
    }

    fn apply_cash_yield(
        &self,
        date: NaiveDate,
        cash: f64,
        open_positions: &[OpenPairPosition],
    ) -> (f64, f64) {
        if !self.config.apply_cash_yield {
            return (cash, 0.0);
        }
        let base_cash = self.cash_yield_base(date, cash, open_positions);
        if base_cash <= 0.0 {
            return (cash, 0.0);
        }
        let daily_rate = if self.config.use_real_selic {
            self.selic_daily_rates
                .as_ref()
                .and_then(|m| m.range(..=date).next_back().map(|(_, &r)| r))
                .unwrap_or_else(|| (1.0 + self.config.selic_fallback_rate).powf(1.0 / 252.0) - 1.0)
        } else {
            (1.0 + self.config.selic_fallback_rate).powf(1.0 / 252.0) - 1.0
        };
        let interest = base_cash * daily_rate;
        (cash + interest, interest)
    }

    fn signal_state(
        &self,
        date: NaiveDate,
        selection: &PairSelection,
        pair_histories: &HashMap<String, Vec<f64>>,
    ) -> (f64, f64, Option<f64>) {
        if self.config.dynamic_beta {
            let history_length = self
                .config
                .rolling_beta_window
                .max(self.config.zscore_window + 1);
            let y_map = &self.data_by_ticker[&selection.y_ticker];
            let x_map = &self.data_by_ticker[&selection.x_ticker];
            let mut aligned_y = Vec::new();
            let mut aligned_x = Vec::new();
            for (&d, yb) in y_map.range(..=date) {
                if let Some(xb) = x_map.get(&d) {
                    if yb.close_sa.is_finite() && xb.close_sa.is_finite() {
                        aligned_y.push(yb.close_sa);
                        aligned_x.push(xb.close_sa);
                    }
                }
            }
            let len = aligned_y.len();
            let tail_start = len.saturating_sub(history_length);
            let ty = &aligned_y[tail_start..];
            let tx = &aligned_x[tail_start..];
            let min_req = 20_usize;
            if ty.len() >= min_req {
                let b_start = ty.len().saturating_sub(self.config.rolling_beta_window);
                let reg = fit_ols(&ty[b_start..], &tx[b_start..]);
                let beta = if reg.beta.is_finite() && reg.beta > 0.0 {
                    reg.beta
                } else {
                    selection.beta
                };
                let spreads: Vec<f64> = ty
                    .iter()
                    .zip(tx.iter())
                    .map(|(&yv, &xv)| yv - beta * xv)
                    .collect();
                let current_spread = *spreads.last().unwrap();
                let history = &spreads[..spreads.len() - 1];
                let zscore = compute_zscore(history, current_spread, self.config.zscore_window);
                return (beta, current_spread, zscore);
            }
        }

        let y_close = self.data_by_ticker[&selection.y_ticker][&date].close_sa;
        let x_close = self.data_by_ticker[&selection.x_ticker][&date].close_sa;
        let spread = y_close - (selection.beta * x_close);
        let history = pair_histories
            .get(&selection.pair_label())
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let zscore = compute_zscore(history, spread, self.config.zscore_window);
        (selection.beta, spread, zscore)
    }

    fn equity_snapshot(
        &self,
        date: NaiveDate,
        cash: f64,
        open_positions: &[OpenPairPosition],
    ) -> EquityPoint {
        let mut unrealized = 0.0;
        let mut gross_exposure = 0.0;
        let mut net_exposure = 0.0;
        let mut equity = cash;

        for pos in open_positions {
            let long_close = self.bar_price(&pos.long_ticker, date, PriceField::CloseSa);
            let short_close = self.bar_price(&pos.short_ticker, date, PriceField::CloseSa);
            let long_value = pos.long_shares * long_close;
            let short_value = pos.short_shares * short_close;
            unrealized += pos.long_shares * (long_close - pos.entry_long_price);
            unrealized += pos.short_shares * (pos.entry_short_price - short_close);
            gross_exposure += long_value + short_value;
            net_exposure += long_value - short_value;
            if self.config.explicit_margin_model {
                equity += pos.margin_posted + long_value + pos.short_notional - short_value;
            }
        }
        if !self.config.explicit_margin_model {
            equity = cash + unrealized;
        }

        EquityPoint {
            date,
            cash,
            cash_yield_base: self.cash_yield_base(date, cash, open_positions),
            unrealized_pnl: unrealized,
            gross_exposure,
            net_exposure,
            open_positions: open_positions.len(),
            regime_ok: self.regime_allows_trading(date),
            equity,
        }
    }

    fn assets_available(
        &self,
        selection: &PairSelection,
        open_positions: &[OpenPairPosition],
    ) -> bool {
        !open_positions.iter().any(|p| {
            p.long_ticker == selection.y_ticker
                || p.short_ticker == selection.y_ticker
                || p.long_ticker == selection.x_ticker
                || p.short_ticker == selection.x_ticker
        })
    }

    fn pair_return_volatility(
        &self,
        date: NaiveDate,
        selection: &PairSelection,
        beta: float_t,
    ) -> Option<f64> {
        let history_length = self.config.zscore_window.max(20);
        let y_map = &self.data_by_ticker[&selection.y_ticker];
        let x_map = &self.data_by_ticker[&selection.x_ticker];
        let mut y_closes = Vec::new();
        let mut x_closes = Vec::new();
        for (&d, yb) in y_map.range(..=date) {
            if let Some(xb) = x_map.get(&d) {
                y_closes.push(yb.close_sa);
                x_closes.push(xb.close_sa);
            }
        }
        let y_rets = pct_change(&y_closes);
        let x_rets = pct_change(&x_closes);
        let paired: Vec<(f64, f64)> = y_rets
            .into_iter()
            .zip(x_rets)
            .filter(|(yr, xr)| yr.is_finite() && xr.is_finite())
            .collect();
        if paired.is_empty() {
            return None;
        }
        let tail_start = paired.len().saturating_sub(history_length);
        let tail = &paired[tail_start..];
        if tail.len() < history_length.min(20) {
            return None;
        }
        let spread_rets: Vec<f64> = tail.iter().map(|(yr, xr)| yr - beta * xr).collect();
        let vol = sample_std(&spread_rets) * 252.0_f64.sqrt();
        if vol.is_finite() && vol > 0.0 {
            Some(vol)
        } else {
            None
        }
    }

    fn plan_entry_position(
        &self,
        date: NaiveDate,
        current_equity: f64,
        selection: &PairSelection,
        direction: SpreadDirection,
        beta: f64,
        open_positions: &[OpenPairPosition],
    ) -> Result<EntryPlan, BlockedReason> {
        if open_positions.len() >= self.config.max_pairs {
            return Err(BlockedReason::PortfolioCap);
        }
        if !self.assets_available(selection, open_positions) {
            return Err(BlockedReason::PortfolioCap);
        }
        let sector_count = open_positions
            .iter()
            .filter(|p| p.sector_group == selection.sector_group)
            .count();
        if sector_count >= self.config.max_sector_pairs {
            return Err(BlockedReason::SectorCap);
        }

        let mut allocation_pct = self.config.pair_allocation_pct;
        if self.config.portfolio_construction == PortfolioConstruction::RiskParity {
            if let Some(pair_vol) = self.pair_return_volatility(date, selection, beta) {
                allocation_pct *= self.config.target_pair_volatility_annual / pair_vol.max(1e-9);
            }
        }
        allocation_pct = allocation_pct.clamp(
            self.config.min_pair_allocation_pct,
            self.config.max_pair_allocation_pct,
        );
        if allocation_pct <= 0.0 {
            return Err(BlockedReason::PortfolioCap);
        }

        let (gross_open, net_open) =
            self.open_exposure_snapshot(date, open_positions, PriceField::OpenSa);
        let gross_capacity =
            ((current_equity * self.config.max_gross_exposure_pct) - gross_open).max(0.0);
        if gross_capacity <= 0.0 {
            return Err(BlockedReason::PortfolioCap);
        }
        let mut allocation_value = (current_equity * allocation_pct).min(gross_capacity);
        if allocation_value <= 0.0 {
            return Err(BlockedReason::PortfolioCap);
        }

        let mut long_notional = allocation_value / (1.0 + beta.abs());
        let mut short_notional = allocation_value - long_notional;
        let (long_ticker, short_ticker, margin_haircut, mut short_borrow_rate, mut short_borrow_source) =
            match direction {
                SpreadDirection::LongSpread => (
                    selection.y_ticker.clone(),
                    selection.x_ticker.clone(),
                    selection.x_margin_haircut,
                    selection.x_borrow_rate_annual,
                    selection.x_borrow_source.clone(),
                ),
                SpreadDirection::ShortSpread => {
                    std::mem::swap(&mut long_notional, &mut short_notional);
                    (
                        selection.x_ticker.clone(),
                        selection.y_ticker.clone(),
                        selection.y_margin_haircut,
                        selection.y_borrow_rate_annual,
                        selection.y_borrow_source.clone(),
                    )
                }
            };

        if !self.config.use_proxy_short_borrow {
            short_borrow_rate = self.config.short_borrow_rate_annual;
            short_borrow_source = "flat_rate".to_string();
        }

        let pair_net_exposure = long_notional - short_notional;
        let current_net_abs = net_open.abs();
        let projected_net_abs = (net_open + pair_net_exposure).abs();
        let net_capacity_abs = current_equity * self.config.max_net_exposure_pct;
        if projected_net_abs > net_capacity_abs && projected_net_abs > current_net_abs {
            if pair_net_exposure.abs() <= 1e-9 {
                return Err(BlockedReason::PortfolioCap);
            }
            let scale = ((net_capacity_abs - current_net_abs) / pair_net_exposure.abs()).max(0.0);
            allocation_value *= scale;
            if allocation_value <= 0.0 {
                return Err(BlockedReason::PortfolioCap);
            }
            long_notional = allocation_value / (1.0 + beta.abs());
            short_notional = allocation_value - long_notional;
            if direction == SpreadDirection::ShortSpread {
                std::mem::swap(&mut long_notional, &mut short_notional);
            }
        }

        let realized_allocation_pct = allocation_value / current_equity.max(1e-9);
        if realized_allocation_pct < self.config.min_pair_allocation_pct * 0.5 {
            return Err(BlockedReason::PortfolioCap);
        }

        Ok(EntryPlan {
            allocation_pct: realized_allocation_pct,
            long_notional,
            short_notional,
            long_ticker,
            short_ticker,
            margin_haircut,
            short_borrow_rate_annual: short_borrow_rate,
            short_borrow_source,
        })
    }

    fn apply_execution_price(&self, price: f64, is_buy: bool) -> (f64, f64) {
        let cost = price * self.config.slippage;
        let effective = if is_buy {
            price * (1.0 + self.config.slippage)
        } else {
            price * (1.0 - self.config.slippage)
        };
        (effective, cost)
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_pending_orders(
        &self,
        date: NaiveDate,
        mut cash: f64,
        pending_orders: &[PendingOrder],
        open_positions: &mut Vec<OpenPairPosition>,
        active_selections: &[PairSelection],
        mut trade_counter: usize,
    ) -> (f64, Vec<ClosedPairTrade>, usize, usize, usize) {
        let mut closed = Vec::new();
        let mut blocked_portfolio = 0_usize;
        let mut blocked_sector = 0_usize;
        let current_equity = self.equity_snapshot(date, cash, open_positions).equity;

        // Exits first.
        for order in pending_orders {
            if order.action == OrderAction::Exit {
                if let Some(idx) = open_positions
                    .iter()
                    .position(|p| p.pair_label == order.pair_label)
                {
                    let pos = open_positions.remove(idx);
                    let trade = self.close_position(
                        date,
                        pos,
                        &order.reason,
                        order.zscore.unwrap_or(0.0),
                    );
                    cash += trade.cash_release - trade.exit_fees;
                    closed.push(trade);
                }
            }
        }

        // Entries second.
        for order in pending_orders {
            if order.action != OrderAction::Entry {
                continue;
            }
            if open_positions.iter().any(|p| p.pair_label == order.pair_label) {
                continue;
            }
            let Some(selection) = active_selections
                .iter()
                .find(|s| s.pair_label() == order.pair_label)
            else {
                continue;
            };
            let Some(direction) = order.direction else {
                continue;
            };
            if !self.assets_available(selection, open_positions) {
                continue;
            }

            let beta = order.beta_override.unwrap_or(selection.beta);
            let plan = match self.plan_entry_position(
                date,
                current_equity,
                selection,
                direction,
                beta,
                open_positions,
            ) {
                Ok(p) => p,
                Err(BlockedReason::PortfolioCap) => {
                    blocked_portfolio += 1;
                    continue;
                }
                Err(BlockedReason::SectorCap) => {
                    blocked_sector += 1;
                    continue;
                }
            };

            let raw_long = self.bar_price(&plan.long_ticker, date, PriceField::OpenSa);
            let raw_short = self.bar_price(&plan.short_ticker, date, PriceField::OpenSa);
            let (entry_long_price, long_slip) = self.apply_execution_price(raw_long, true);
            let (entry_short_price, short_slip) = self.apply_execution_price(raw_short, false);
            let long_shares = plan.long_notional / entry_long_price;
            let short_shares = plan.short_notional / entry_short_price;
            let entry_fees = (plan.long_notional + plan.short_notional) * self.config.fee_rate;
            let margin_posted = if self.config.explicit_margin_model {
                plan.short_notional * plan.margin_haircut
            } else {
                0.0
            };

            if self.config.explicit_margin_model {
                cash -= plan.long_notional + entry_fees + margin_posted;
            } else {
                cash -= entry_fees;
            }

            open_positions.push(OpenPairPosition {
                position_id: format!("pair_{trade_counter:05}"),
                window_id: selection.trade_start.to_string(),
                pair_label: order.pair_label.clone(),
                y_ticker: selection.y_ticker.clone(),
                x_ticker: selection.x_ticker.clone(),
                sector_group: selection.sector_group.clone(),
                long_ticker: plan.long_ticker,
                short_ticker: plan.short_ticker,
                direction,
                beta,
                z_entry: order.zscore.unwrap_or(0.0),
                entry_signal_date: order.signal_date,
                entry_date: date,
                entry_long_price,
                entry_short_price,
                long_shares,
                short_shares,
                long_notional: plan.long_notional,
                short_notional: plan.short_notional,
                gross_exposure_entry: plan.long_notional + plan.short_notional,
                allocation_pct: plan.allocation_pct,
                entry_fees,
                entry_slippage_cost: (long_shares * long_slip) + (short_shares * short_slip),
                margin_posted,
                margin_haircut: plan.margin_haircut,
                short_borrow_rate_annual: plan.short_borrow_rate_annual,
                short_borrow_source: plan.short_borrow_source,
                holding_days: 0,
                dividend_pnl: 0.0,
                short_borrow_cost: 0.0,
            });
            trade_counter += 1;
        }

        (cash, closed, trade_counter, blocked_portfolio, blocked_sector)
    }

    fn apply_carry_costs(
        &self,
        date: NaiveDate,
        mut cash: f64,
        open_positions: &mut [OpenPairPosition],
    ) -> f64 {
        for pos in open_positions {
            let daily_short_rate = pos.short_borrow_rate_annual / 252.0;
            let long_div = self.data_by_ticker[&pos.long_ticker][&date].dividends;
            let short_div = self.data_by_ticker[&pos.short_ticker][&date].dividends;
            if long_div > 0.0 {
                let credit = long_div * pos.long_shares;
                cash += credit;
                pos.dividend_pnl += credit;
            }
            if short_div > 0.0 {
                let debit = short_div * pos.short_shares;
                cash -= debit;
                pos.dividend_pnl -= debit;
            }
            let short_close = self.bar_price(&pos.short_ticker, date, PriceField::CloseSa);
            let borrow_cost = pos.short_shares * short_close * daily_short_rate;
            cash -= borrow_cost;
            pos.short_borrow_cost += borrow_cost;
        }
        cash
    }

    fn close_position(
        &self,
        date: NaiveDate,
        pos: OpenPairPosition,
        reason: &str,
        z_exit: f64,
    ) -> ClosedPairTrade {
        let raw_long = self.bar_price(&pos.long_ticker, date, PriceField::CloseSa);
        let raw_short = self.bar_price(&pos.short_ticker, date, PriceField::CloseSa);
        let (exit_long_price, long_slip) = self.apply_execution_price(raw_long, false);
        let (exit_short_price, short_slip) = self.apply_execution_price(raw_short, true);

        let long_exit_value = pos.long_shares * exit_long_price;
        let short_exit_value = pos.short_shares * exit_short_price;
        let gross_pnl = (pos.long_shares * (exit_long_price - pos.entry_long_price))
            + (pos.short_shares * (pos.entry_short_price - exit_short_price));
        let gross_exposure_exit = long_exit_value + short_exit_value;
        let exit_fees = gross_exposure_exit * self.config.fee_rate;
        let total_fees = pos.entry_fees + exit_fees;
        let net_pnl = gross_pnl + pos.dividend_pnl - pos.short_borrow_cost - total_fees;
        let cash_release = if self.config.explicit_margin_model {
            long_exit_value + pos.short_notional - short_exit_value + pos.margin_posted
        } else {
            gross_pnl
        };

        ClosedPairTrade {
            position_id: pos.position_id,
            window_id: pos.window_id,
            pair_label: pos.pair_label,
            y_ticker: pos.y_ticker,
            x_ticker: pos.x_ticker,
            sector_group: pos.sector_group,
            long_ticker: pos.long_ticker,
            short_ticker: pos.short_ticker,
            direction: pos.direction,
            entry_signal_date: pos.entry_signal_date,
            entry_date: pos.entry_date,
            exit_date: date,
            exit_reason: reason.to_string(),
            beta: pos.beta,
            z_entry: pos.z_entry,
            z_exit,
            entry_long_price: pos.entry_long_price,
            entry_short_price: pos.entry_short_price,
            exit_long_price,
            exit_short_price,
            long_shares: pos.long_shares,
            short_shares: pos.short_shares,
            long_notional: pos.long_notional,
            short_notional: pos.short_notional,
            gross_exposure_entry: pos.gross_exposure_entry,
            gross_exposure_exit,
            allocation_pct: pos.allocation_pct,
            gross_pnl,
            net_pnl,
            entry_fees: pos.entry_fees,
            exit_fees,
            fees_paid: total_fees,
            slippage_cost: pos.entry_slippage_cost
                + (pos.long_shares * long_slip)
                + (pos.short_shares * short_slip),
            short_borrow_cost: pos.short_borrow_cost,
            short_borrow_rate_annual: pos.short_borrow_rate_annual,
            short_borrow_source: pos.short_borrow_source,
            dividend_pnl: pos.dividend_pnl,
            margin_posted: pos.margin_posted,
            margin_haircut: pos.margin_haircut,
            cash_release,
            holding_days: pos.holding_days,
        }
    }
}

#[allow(non_camel_case_types)]
type float_t = f64;

fn upsert_pending_order(orders: &mut Vec<PendingOrder>, order: PendingOrder) {
    if let Some(existing) = orders.iter_mut().find(|o| o.pair_label == order.pair_label) {
        *existing = order;
    } else {
        orders.push(order);
    }
}

/// Linear interpolation quantile matching `pandas.Series.quantile(q)`.
fn linear_quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * ((n - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - (lo as f64);
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

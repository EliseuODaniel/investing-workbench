//! Domain models for B3 cointegration-based pairs trading.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Raw OHLCV bar with corporate actions (dividends and stock splits).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OhlcvBar {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: f64,
    pub volume: f64,
    pub dividends: f64,
    pub stock_splits: f64,
}

impl OhlcvBar {
    /// Convenience constructor for synthetic or action-free bars.
    pub fn simple(date: NaiveDate, close: f64, volume: f64) -> Self {
        Self {
            date,
            open: close,
            high: close * 1.01,
            low: close * 0.99,
            close,
            adj_close: close,
            volume,
            dividends: 0.0,
            stock_splits: 0.0,
        }
    }
}

/// Split-adjusted OHLCV bar preserving dividends separately.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AdjustedOhlcvBar {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: f64,
    pub volume: f64,
    pub dividends: f64,
    pub stock_splits: f64,
    pub open_sa: f64,
    pub high_sa: f64,
    pub low_sa: f64,
    pub close_sa: f64,
    pub split_adjustment_factor: f64,
}

/// Optional per-ticker borrow override (e.g. from a B3 BTC snapshot).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BorrowOverride {
    pub ticker: String,
    pub borrow_rate_annual: Option<f64>,
    pub short_eligible: Option<bool>,
    pub margin_haircut: Option<f64>,
    pub source: String,
}

impl BorrowOverride {
    pub fn new(ticker: impl Into<String>) -> Self {
        Self {
            ticker: ticker.into(),
            borrow_rate_annual: None,
            short_eligible: None,
            margin_haircut: None,
            source: "snapshot".to_string(),
        }
    }
}

/// Universe asset diagnostic record.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct UniverseAsset {
    pub ticker: String,
    pub sector_group: String,
    pub rows: usize,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub median_notional_brl: f64,
    pub min_close: f64,
    pub max_close: f64,
    pub short_eligible: bool,
    pub borrow_proxy_rate_annual: f64,
    pub short_score: f64,
    pub realized_vol_annual: f64,
    pub margin_haircut: f64,
    pub borrow_source: String,
}

/// Selected cointegrated pair for a trading window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairSelection {
    pub y_ticker: String,
    pub x_ticker: String,
    pub sector_group: String,
    pub formation_start: NaiveDate,
    pub formation_end: NaiveDate,
    pub trade_start: NaiveDate,
    pub trade_end: NaiveDate,
    pub return_corr: f64,
    pub level_corr: f64,
    pub coint_t_stat: f64,
    pub coint_pvalue: f64,
    pub adf_stat: f64,
    pub adf_pvalue: f64,
    pub beta: f64,
    pub intercept: f64,
    pub half_life: f64,
    pub same_group: bool,
    pub y_borrow_rate_annual: f64,
    pub x_borrow_rate_annual: f64,
    pub y_short_score: f64,
    pub x_short_score: f64,
    pub y_margin_haircut: f64,
    pub x_margin_haircut: f64,
    pub y_borrow_source: String,
    pub x_borrow_source: String,
    pub stability_score: f64,
    pub structural_break_risk: f64,
    pub ranking_score: f64,
    #[serde(skip)]
    pub spread_history_seed: Vec<f64>,
}

impl PairSelection {
    pub fn pair_label(&self) -> String {
        format!("{}~{}", self.y_ticker, self.x_ticker)
    }
}

/// Pending entry or exit order queued at close for next-bar open execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingOrder {
    pub pair_label: String,
    pub action: OrderAction,
    pub signal_date: NaiveDate,
    pub execute_date: NaiveDate,
    pub reason: String,
    pub direction: Option<SpreadDirection>,
    pub zscore: Option<f64>,
    pub beta_override: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderAction {
    Entry,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpreadDirection {
    LongSpread,
    ShortSpread,
}

impl SpreadDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LongSpread => "long_spread",
            Self::ShortSpread => "short_spread",
        }
    }
}

/// Active open pair position.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenPairPosition {
    pub position_id: String,
    pub window_id: String,
    pub pair_label: String,
    pub y_ticker: String,
    pub x_ticker: String,
    pub sector_group: String,
    pub long_ticker: String,
    pub short_ticker: String,
    pub direction: SpreadDirection,
    pub beta: f64,
    pub z_entry: f64,
    pub entry_signal_date: NaiveDate,
    pub entry_date: NaiveDate,
    pub entry_long_price: f64,
    pub entry_short_price: f64,
    pub long_shares: f64,
    pub short_shares: f64,
    pub long_notional: f64,
    pub short_notional: f64,
    pub gross_exposure_entry: f64,
    pub allocation_pct: f64,
    pub entry_fees: f64,
    pub entry_slippage_cost: f64,
    pub margin_posted: f64,
    pub margin_haircut: f64,
    pub short_borrow_rate_annual: f64,
    pub short_borrow_source: String,
    pub holding_days: usize,
    pub dividend_pnl: f64,
    pub short_borrow_cost: f64,
}

/// Closed pair trade record with full cost and PnL attribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ClosedPairTrade {
    pub position_id: String,
    pub window_id: String,
    pub pair_label: String,
    pub y_ticker: String,
    pub x_ticker: String,
    pub sector_group: String,
    pub long_ticker: String,
    pub short_ticker: String,
    pub direction: SpreadDirection,
    pub entry_signal_date: NaiveDate,
    pub entry_date: NaiveDate,
    pub exit_date: NaiveDate,
    pub exit_reason: String,
    pub beta: f64,
    pub z_entry: f64,
    pub z_exit: f64,
    pub entry_long_price: f64,
    pub entry_short_price: f64,
    pub exit_long_price: f64,
    pub exit_short_price: f64,
    pub long_shares: f64,
    pub short_shares: f64,
    pub long_notional: f64,
    pub short_notional: f64,
    pub gross_exposure_entry: f64,
    pub gross_exposure_exit: f64,
    pub allocation_pct: f64,
    pub gross_pnl: f64,
    pub net_pnl: f64,
    pub entry_fees: f64,
    pub exit_fees: f64,
    pub fees_paid: f64,
    pub slippage_cost: f64,
    pub short_borrow_cost: f64,
    pub short_borrow_rate_annual: f64,
    pub short_borrow_source: String,
    pub dividend_pnl: f64,
    pub margin_posted: f64,
    pub margin_haircut: f64,
    pub cash_release: f64,
    pub holding_days: usize,
}

/// Daily equity and exposure snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct EquityPoint {
    pub date: NaiveDate,
    pub cash: f64,
    pub cash_yield_base: f64,
    pub unrealized_pnl: f64,
    pub gross_exposure: f64,
    pub net_exposure: f64,
    pub open_positions: usize,
    pub regime_ok: bool,
    pub equity: f64,
}

/// Portfolio construction sizing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PortfolioConstruction {
    EqualNotional,
    RiskParity,
}

/// Benchmark regime filter mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RegimeFilter {
    None,
    BenchmarkMaVol,
}

/// Configuration for the walk-forward cointegration pairs-trading backtester.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairsTradingConfig {
    pub initial_capital: f64,
    pub formation_window: usize,
    pub test_window: usize,
    pub step_window: usize,
    pub entry_zscore: f64,
    pub exit_zscore: f64,
    pub stop_zscore: f64,
    pub max_holding_days: usize,
    pub max_pairs: usize,
    pub pair_allocation_pct: f64,
    pub min_median_notional_brl: f64,
    pub min_price: f64,
    pub min_return_corr: f64,
    pub min_level_corr: f64,
    pub max_coint_pvalue: f64,
    pub min_half_life: f64,
    pub max_half_life: f64,
    pub min_stability_score: f64,
    pub max_structural_break_risk: f64,
    pub min_beta_abs: f64,
    pub max_beta_abs: f64,
    pub zscore_window: usize,
    pub fee_rate: f64,
    pub slippage: f64,
    pub short_borrow_rate_annual: f64,
    pub use_proxy_short_borrow: bool,
    pub proxy_borrow_base_rate_annual: f64,
    pub proxy_borrow_max_rate_annual: f64,
    pub proxy_min_short_score: f64,
    pub proxy_borrow_vol_floor: f64,
    pub proxy_borrow_vol_cap: f64,
    pub apply_cash_yield: bool,
    pub use_real_selic: bool,
    pub selic_fallback_rate: f64,
    pub cash_collateral_ratio: f64,
    pub explicit_margin_model: bool,
    pub short_margin_haircut: f64,
    pub dynamic_beta: bool,
    pub rolling_beta_window: usize,
    pub regime_filter: RegimeFilter,
    pub regime_ma_window: usize,
    pub regime_max_deviation: f64,
    pub regime_vol_window: usize,
    pub regime_vol_lookback: usize,
    pub regime_vol_quantile: f64,
    pub portfolio_construction: PortfolioConstruction,
    pub target_pair_volatility_annual: f64,
    pub min_pair_allocation_pct: f64,
    pub max_pair_allocation_pct: f64,
    pub max_gross_exposure_pct: f64,
    pub max_net_exposure_pct: f64,
    pub max_sector_pairs: usize,
}

impl Default for PairsTradingConfig {
    fn default() -> Self {
        Self {
            initial_capital: 100_000.0,
            formation_window: 252,
            test_window: 21,
            step_window: 21,
            entry_zscore: 2.0,
            exit_zscore: 0.5,
            stop_zscore: 4.0,
            max_holding_days: 30,
            max_pairs: 3,
            pair_allocation_pct: 0.30,
            min_median_notional_brl: 90_000_000.0,
            min_price: 5.0,
            min_return_corr: 0.25,
            min_level_corr: 0.10,
            max_coint_pvalue: 0.10,
            min_half_life: 2.0,
            max_half_life: 60.0,
            min_stability_score: 0.35,
            max_structural_break_risk: 0.75,
            min_beta_abs: 0.10,
            max_beta_abs: 3.00,
            zscore_window: 60,
            fee_rate: 0.0003,
            slippage: 0.0005,
            short_borrow_rate_annual: 0.05,
            use_proxy_short_borrow: false,
            proxy_borrow_base_rate_annual: 0.03,
            proxy_borrow_max_rate_annual: 0.12,
            proxy_min_short_score: 0.35,
            proxy_borrow_vol_floor: 0.20,
            proxy_borrow_vol_cap: 0.80,
            apply_cash_yield: false,
            use_real_selic: false,
            selic_fallback_rate: 0.13,
            cash_collateral_ratio: 1.0,
            explicit_margin_model: false,
            short_margin_haircut: 0.50,
            dynamic_beta: false,
            rolling_beta_window: 60,
            regime_filter: RegimeFilter::None,
            regime_ma_window: 63,
            regime_max_deviation: 0.08,
            regime_vol_window: 21,
            regime_vol_lookback: 252,
            regime_vol_quantile: 0.75,
            portfolio_construction: PortfolioConstruction::EqualNotional,
            target_pair_volatility_annual: 0.18,
            min_pair_allocation_pct: 0.08,
            max_pair_allocation_pct: 0.40,
            max_gross_exposure_pct: 1.50,
            max_net_exposure_pct: 0.20,
            max_sector_pairs: 1,
        }
    }
}

/// Complete output of a walk-forward pairs backtest run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairsBacktestResult {
    pub equity: Vec<EquityPoint>,
    pub trades: Vec<ClosedPairTrade>,
    pub selections: Vec<PairSelection>,
    pub eligible_universe: Vec<UniverseAsset>,
    pub common_index: Vec<NaiveDate>,
    pub first_trade_date: Option<NaiveDate>,
    pub cash_yield_total: f64,
    pub regime_blocked_entries: usize,
    pub portfolio_cap_blocked_entries: usize,
    pub sector_cap_blocked_entries: usize,
}

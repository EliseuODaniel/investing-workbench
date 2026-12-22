//! IBOV snapshot reconstitution segment planning and batch sensitivity runner.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, Duration, NaiveDate};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::backtester::CointegrationPairsBacktester;
use super::models::{BorrowOverride, OhlcvBar, PairsBacktestResult, PairsTradingConfig};

/// Official B3 IBOVESPA quadrimestral rebalance months (January, May, September).
pub const IBOV_REBALANCE_MONTHS: [u32; 3] = [1, 5, 9];

/// Build the official B3 BDI PDF URL for a given date.
pub fn build_bdi_pdf_url(as_of_date: NaiveDate) -> String {
    let iso = as_of_date.format("%Y-%m-%d");
    let compact = as_of_date.format("%Y%m%d");
    format!("https://arquivos.b3.com.br/bdi/download/bdi/{iso}/BDI_02_{compact}.pdf")
}

/// Return sorted rebalance anchor dates for IBOV reconstitution windows between `start_date` and `end_date`.
///
/// Mirrors `iter_rebalance_anchor_dates` from `ibov_history.py`.
pub fn iter_rebalance_anchor_dates(
    start_date: NaiveDate,
    end_date: NaiveDate,
) -> Result<Vec<NaiveDate>, String> {
    if end_date < start_date {
        return Err("end_date must be greater than or equal to start_date".to_string());
    }

    let mut anchors = Vec::new();
    let mut year = start_date.year();
    let mut month = start_date.month();
    loop {
        let cursor = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| format!("invalid calendar date {year}-{month:02}-01"))?;
        if cursor > end_date {
            break;
        }
        if IBOV_REBALANCE_MONTHS.contains(&cursor.month()) && cursor >= start_date {
            anchors.push(cursor);
        }
        month += 1;
        if month == 13 {
            month = 1;
            year += 1;
        }
    }

    if !anchors.contains(&start_date) {
        anchors.insert(0, start_date);
    }
    anchors.sort();
    anchors.dedup();
    Ok(anchors)
}

/// Resolved official IBOV constituent snapshot for a specific rebalance date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct IbovSnapshot {
    pub requested_as_of_date: NaiveDate,
    pub resolved_as_of_date: NaiveDate,
    pub tickers: Vec<String>,
    pub validity_label: Option<String>,
}

/// One time-bounded segment in a reconstituted IBOV backtest plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ReconstitutionSegmentPlan {
    pub segment_id: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub requested_as_of_date: NaiveDate,
    pub resolved_as_of_date: NaiveDate,
    pub tickers: Vec<String>,
}

/// Build non-overlapping reconstitution segments from resolved IBOV snapshots over `[start_date, end_date]`.
///
/// Mirrors `PairsTradingService._build_reconstitution_segments` segment-boundary logic.
pub fn build_reconstitution_segment_plan(
    start_date: NaiveDate,
    end_date: NaiveDate,
    snapshots: &[IbovSnapshot],
) -> Result<Vec<ReconstitutionSegmentPlan>, String> {
    if end_date < start_date {
        return Err("end_date must be greater than or equal to start_date".to_string());
    }
    if snapshots.is_empty() {
        return Ok(Vec::new());
    }

    let mut ordered: Vec<&IbovSnapshot> = snapshots.iter().collect();
    ordered.sort_by_key(|s| s.resolved_as_of_date);

    // Filter to strictly increasing resolved dates <= end_date, keeping the initial snapshot first.
    let mut specs: Vec<&IbovSnapshot> = Vec::new();
    for snap in ordered {
        if let Some(last) = specs.last() {
            if snap.resolved_as_of_date <= last.resolved_as_of_date {
                continue;
            }
            if snap.resolved_as_of_date > end_date {
                continue;
            }
        }
        specs.push(snap);
    }

    let mut segments = Vec::with_capacity(specs.len());
    for (idx, snap) in specs.iter().enumerate() {
        let seg_start = if idx == 0 {
            start_date
        } else {
            snap.resolved_as_of_date.max(start_date)
        };
        let seg_end = if idx + 1 < specs.len() {
            let next_start = specs[idx + 1].resolved_as_of_date;
            end_date.min(next_start - Duration::days(1))
        } else {
            end_date
        };
        if seg_end < seg_start {
            continue;
        }
        segments.push(ReconstitutionSegmentPlan {
            segment_id: format!("segment_{:03}", segments.len() + 1),
            start_date: seg_start,
            end_date: seg_end,
            requested_as_of_date: snap.requested_as_of_date,
            resolved_as_of_date: snap.resolved_as_of_date,
            tickers: snap.tickers.clone(),
        });
    }

    Ok(segments)
}

// ---------------------------------------------------------------------------
// Batch sensitivity runner
// ---------------------------------------------------------------------------

/// Definition of one sensitivity scenario for batch backtest execution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityScenario {
    pub scenario_id: String,
    pub label: String,
    pub require_cointegration: bool,
    pub config: PairsTradingConfig,
}

/// Summary and full result of one executed sensitivity scenario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SensitivityScenarioResult {
    pub scenario_id: String,
    pub label: String,
    pub require_cointegration: bool,
    pub final_equity: f64,
    pub total_return: f64,
    pub max_drawdown: f64,
    pub trade_count: usize,
    pub total_net_pnl: f64,
    pub result: PairsBacktestResult,
}

/// Build the default 3-scenario sensitivity suite matching `PairsTradingService._resolve_scenario_plan(batch_mode=True)`.
pub fn default_sensitivity_scenarios(base_config: &PairsTradingConfig) -> Vec<SensitivityScenario> {
    let mut low_friction = base_config.clone();
    low_friction.fee_rate = 0.0;
    low_friction.slippage = 0.0;
    low_friction.short_borrow_rate_annual = 0.0;
    low_friction.use_proxy_short_borrow = false;

    vec![
        SensitivityScenario {
            scenario_id: "realistic_cointegration".to_string(),
            label: "Realistic cointegration".to_string(),
            require_cointegration: true,
            config: base_config.clone(),
        },
        SensitivityScenario {
            scenario_id: "low_friction_cointegration".to_string(),
            label: "Low friction cointegration".to_string(),
            require_cointegration: true,
            config: low_friction,
        },
        SensitivityScenario {
            scenario_id: "no_cointegration_filter".to_string(),
            label: "No cointegration filter".to_string(),
            require_cointegration: false,
            config: base_config.clone(),
        },
    ]
}

fn compute_max_drawdown(equity_values: &[f64]) -> f64 {
    let mut peak = f64::NEG_INFINITY;
    let mut max_dd = 0.0_f64;
    for &eq in equity_values {
        if eq > peak {
            peak = eq;
        }
        if peak > 0.0 {
            let dd = (eq / peak) - 1.0;
            if dd < max_dd {
                max_dd = dd;
            }
        }
    }
    max_dd
}

/// Execute a batch of pairs-trading sensitivity scenarios in parallel via `rayon`.
pub fn run_batch_sensitivity(
    data_by_ticker: &HashMap<String, Vec<OhlcvBar>>,
    sector_map: &HashMap<String, String>,
    scenarios: &[SensitivityScenario],
    benchmark_data: Option<&[OhlcvBar]>,
    borrow_overrides: &HashMap<String, BorrowOverride>,
    selic_daily_rates: Option<&BTreeMap<NaiveDate, f64>>,
) -> Vec<SensitivityScenarioResult> {
    scenarios
        .par_iter()
        .map(|scenario| {
            let bt = CointegrationPairsBacktester::with_options(
                data_by_ticker.clone(),
                sector_map.clone(),
                scenario.config.clone(),
                benchmark_data.map(|b| b.to_vec()),
                borrow_overrides.clone(),
                selic_daily_rates.cloned(),
            );
            let result = bt.run(scenario.require_cointegration);
            let initial_capital = scenario.config.initial_capital;
            let final_equity = result
                .equity
                .last()
                .map(|p| p.equity)
                .unwrap_or(initial_capital);
            let total_return = if initial_capital > 0.0 {
                (final_equity / initial_capital) - 1.0
            } else {
                0.0
            };
            let eq_series: Vec<f64> = result.equity.iter().map(|p| p.equity).collect();
            let max_drawdown = compute_max_drawdown(&eq_series);
            let trade_count = result.trades.len();
            let total_net_pnl: f64 = result.trades.iter().map(|t| t.net_pnl).sum();

            SensitivityScenarioResult {
                scenario_id: scenario.scenario_id.clone(),
                label: scenario.label.clone(),
                require_cointegration: scenario.require_cointegration,
                final_equity,
                total_return,
                max_drawdown,
                trade_count,
                total_net_pnl,
                result,
            }
        })
        .collect()
}

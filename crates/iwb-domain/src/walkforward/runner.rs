//! Rolling walk-forward validation preserving the full execution cost & liquidity contract.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::backtest::{BacktestEngine, BacktestEngineConfig, MarketBar};
use crate::error::{DomainError, DomainResult};
use crate::stats::calculate_metrics;
use crate::strategies::build_strategy_by_key;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardCandidateSpec {
    pub name: String,
    pub strategy_key: String,
    #[serde(default)]
    pub parameters: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardRunConfig {
    pub candidates: Vec<WalkForwardCandidateSpec>,
    pub train_window_bars: usize,
    pub test_window_bars: usize,
    pub step_bars: usize,
    pub engine_config: BacktestEngineConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardMetricsSnapshot {
    pub total_return: f64,
    pub cagr: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown: f64,
    pub volatility: f64,
    pub total_trades: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardWindowResult {
    pub window_id: String,
    pub strategy_name: String,
    pub train_start: DateTime<Utc>,
    pub train_end: DateTime<Utc>,
    pub test_start: DateTime<Utc>,
    pub test_end: DateTime<Utc>,
    pub train_metrics: WalkForwardMetricsSnapshot,
    pub test_metrics: WalkForwardMetricsSnapshot,
    pub selected_on_train: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardStrategySummary {
    pub strategy_name: String,
    pub window_count: usize,
    pub selected_count: usize,
    pub avg_train_total_return: f64,
    pub avg_test_total_return: f64,
    pub avg_train_sharpe_ratio: f64,
    pub avg_test_sharpe_ratio: f64,
    pub worst_test_max_drawdown: f64,
    pub positive_test_windows: usize,
    pub positive_test_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardExecutionReport {
    pub validation_kind: String,
    pub selection_metric: String,
    pub window_count: usize,
    pub strategy_names: Vec<String>,
    pub results: Vec<WalkForwardWindowResult>,
    pub strategy_summaries: Vec<WalkForwardStrategySummary>,
    pub warnings: Vec<String>,
}

pub fn run_rolling_walkforward(
    bars: &[MarketBar],
    config: &WalkForwardRunConfig,
) -> DomainResult<WalkForwardExecutionReport> {
    if config.candidates.is_empty() {
        return Err(DomainError::InvalidInput(
            "No strategies available for walk-forward validation".into(),
        ));
    }
    if config.train_window_bars == 0 || config.test_window_bars == 0 || config.step_bars == 0 {
        return Err(DomainError::InvalidInput(
            "train_window_bars, test_window_bars, and step_bars must be positive".into(),
        ));
    }

    let mut windows = Vec::new();
    let mut cursor = config.train_window_bars;
    while cursor + config.test_window_bars <= bars.len() {
        windows.push((
            cursor - config.train_window_bars,
            cursor,
            cursor,
            cursor + config.test_window_bars,
        ));
        cursor += config.step_bars;
    }

    if windows.is_empty() {
        return Err(DomainError::InvalidInput(
            "Not enough data to build any train/test windows".into(),
        ));
    }

    let mut results = Vec::with_capacity(windows.len() * config.candidates.len());

    for (idx, &(tr_start, tr_end, te_start, te_end)) in windows.iter().enumerate() {
        let window_id = format!("window_{:03}", idx + 1);
        let train_bars = &bars[tr_start..tr_end];
        let test_bars = &bars[te_start..te_end];

        let mut train_evals = Vec::with_capacity(config.candidates.len());
        for cand in &config.candidates {
            let m = evaluate_candidate(train_bars, cand, &config.engine_config)?;
            train_evals.push((cand, m));
        }

        let selected_name = train_evals
            .iter()
            .max_by(|(_, ma), (_, mb)| {
                let sa = if ma.sharpe_ratio.is_finite() {
                    ma.sharpe_ratio
                } else {
                    f64::NEG_INFINITY
                };
                let sb = if mb.sharpe_ratio.is_finite() {
                    mb.sharpe_ratio
                } else {
                    f64::NEG_INFINITY
                };
                sa.total_cmp(&sb)
            })
            .map(|(c, _)| c.name.clone())
            .unwrap_or_default();

        for (cand, train_metrics) in train_evals {
            let test_metrics = evaluate_candidate(test_bars, cand, &config.engine_config)?;
            results.push(WalkForwardWindowResult {
                window_id: window_id.clone(),
                strategy_name: cand.name.clone(),
                train_start: train_bars[0].timestamp,
                train_end: train_bars[train_bars.len() - 1].timestamp,
                test_start: test_bars[0].timestamp,
                test_end: test_bars[test_bars.len() - 1].timestamp,
                train_metrics,
                test_metrics,
                selected_on_train: cand.name == selected_name,
            });
        }
    }

    let strategy_summaries = config
        .candidates
        .iter()
        .map(|cand| {
            let rows: Vec<&WalkForwardWindowResult> = results
                .iter()
                .filter(|r| r.strategy_name == cand.name)
                .collect();
            let count = rows.len();
            let denom = count.max(1) as f64;
            let selected_count = rows.iter().filter(|r| r.selected_on_train).count();
            let avg_train_total_return =
                rows.iter().map(|r| r.train_metrics.total_return).sum::<f64>() / denom;
            let avg_test_total_return =
                rows.iter().map(|r| r.test_metrics.total_return).sum::<f64>() / denom;
            let avg_train_sharpe_ratio =
                rows.iter().map(|r| r.train_metrics.sharpe_ratio).sum::<f64>() / denom;
            let avg_test_sharpe_ratio =
                rows.iter().map(|r| r.test_metrics.sharpe_ratio).sum::<f64>() / denom;
            let worst_test_max_drawdown = rows
                .iter()
                .map(|r| r.test_metrics.max_drawdown)
                .fold(0.0_f64, f64::min);
            let positive_test_windows = rows
                .iter()
                .filter(|r| r.test_metrics.total_return > 0.0)
                .count();
            WalkForwardStrategySummary {
                strategy_name: cand.name.clone(),
                window_count: count,
                selected_count,
                avg_train_total_return,
                avg_test_total_return,
                avg_train_sharpe_ratio,
                avg_test_sharpe_ratio,
                worst_test_max_drawdown,
                positive_test_windows,
                positive_test_rate: positive_test_windows as f64 / denom,
            }
        })
        .collect();

    let is_multi = config.candidates.len() > 1;
    let validation_kind = if is_multi {
        "rolling_strategy_selection_oos".to_string()
    } else {
        "rolling_fixed_parameter_oos".to_string()
    };
    let warnings = if is_multi {
        Vec::new()
    } else {
        vec![
            "Only one fixed strategy was supplied; training windows do not optimize \
             parameters. Treat this as rolling out-of-sample diagnostics."
                .into(),
        ]
    };

    Ok(WalkForwardExecutionReport {
        validation_kind,
        selection_metric: "sharpe_ratio".to_string(),
        window_count: windows.len(),
        strategy_names: config.candidates.iter().map(|c| c.name.clone()).collect(),
        results,
        strategy_summaries,
        warnings,
    })
}

fn evaluate_candidate(
    bars: &[MarketBar],
    cand: &WalkForwardCandidateSpec,
    engine_config: &BacktestEngineConfig,
) -> DomainResult<WalkForwardMetricsSnapshot> {
    let mut strategy = build_strategy_by_key(&cand.strategy_key, &cand.parameters)?;
    let mut engine = BacktestEngine::new(engine_config.clone())?;
    let res = engine.run(bars, strategy.as_mut());
    let m = calculate_metrics(
        &res.equity,
        &res.trades,
        engine_config.initial_cash,
        None,
        res.total_interest_earned,
    );
    Ok(WalkForwardMetricsSnapshot {
        total_return: m.total_return,
        cagr: m.cagr,
        sharpe_ratio: m.sharpe_ratio,
        max_drawdown: m.max_drawdown,
        volatility: m.volatility,
        total_trades: m.total_trades,
    })
}

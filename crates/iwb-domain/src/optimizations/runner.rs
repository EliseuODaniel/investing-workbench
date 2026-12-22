//! Parallel (`rayon`) grid and random strategy optimization with complete ordered trial ledger,
//! Deflated Sharpe Ratio (DSR), and CSCV / PBO overfitting diagnostics.

use std::collections::BTreeMap;

use rand::Rng;
use rand_pcg::Pcg64Mcg;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::backtest::{BacktestEngine, BacktestEngineConfig, MarketBar};
use crate::error::{DomainError, DomainResult};
use crate::stats::{
    CscvPboResult, PerformanceMetrics, calculate_metrics, deflated_sharpe_probability,
    expected_maximum_sharpe, probability_of_backtest_overfitting,
};
use crate::strategies::build_strategy_by_key;

use super::{OptimizationObjective, SearchSpaceAxis};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationMode {
    #[default]
    Grid,
    Random,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationDirection {
    #[default]
    Maximize,
    Minimize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationRunConfig {
    pub strategy_key: String,
    pub base_parameters: BTreeMap<String, serde_json::Value>,
    pub axes: Vec<SearchSpaceAxis>,
    pub objective: OptimizationObjective,
    pub direction: OptimizationDirection,
    pub mode: OptimizationMode,
    pub max_trials: Option<usize>,
    pub random_seed: u64,
    pub engine_config: BacktestEngineConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationTrialLedgerEntry {
    pub trial_number: usize,
    pub trial_id: String,
    pub strategy_key: String,
    pub parameters: BTreeMap<String, serde_json::Value>,
    pub status: String,
    pub objective_value: Option<f64>,
    pub metrics: Option<PerformanceMetrics>,
    pub deflated_sharpe_benchmark: Option<f64>,
    pub deflated_sharpe_probability: Option<f64>,
    pub multiple_testing_adjusted_sharpe_confidence: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TrialLedgerSummary {
    pub planned: usize,
    pub attempted: usize,
    pub completed: usize,
    pub failed: usize,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DeflatedSharpeSummary {
    pub status: String,
    pub selection_hurdle_annualized: f64,
    pub best_probability: Option<f64>,
    pub trial_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationResearchValidation {
    pub trial_ledger: TrialLedgerSummary,
    pub deflated_sharpe: DeflatedSharpeSummary,
    pub pbo: CscvPboResult,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationExecutionReport {
    pub strategy_key: String,
    pub objective: OptimizationObjective,
    pub direction: OptimizationDirection,
    pub mode: OptimizationMode,
    pub trial_count: usize,
    pub completed_trial_count: usize,
    pub truncated: bool,
    pub ordered_trials: Vec<OptimizationTrialLedgerEntry>,
    pub ranked_trials: Vec<OptimizationTrialLedgerEntry>,
    pub research_validation: OptimizationResearchValidation,
    pub warnings: Vec<String>,
}

pub fn expand_search_space(
    axes: &[SearchSpaceAxis],
    mode: OptimizationMode,
    max_trials: Option<usize>,
    seed: u64,
) -> DomainResult<(Vec<BTreeMap<String, serde_json::Value>>, bool)> {
    let mut expanded_axes: Vec<(String, Vec<serde_json::Value>)> = Vec::with_capacity(axes.len());
    for axis in axes {
        match axis {
            SearchSpaceAxis::Values { name, values } => {
                if values.is_empty() {
                    return Err(DomainError::InvalidInput(format!(
                        "Search axis '{name}' has no values"
                    )));
                }
                expanded_axes.push((name.clone(), values.clone()));
            }
            SearchSpaceAxis::Range {
                name,
                start,
                stop,
                step,
            } => {
                if *step <= 0.0 || !step.is_finite() || stop < start {
                    return Err(DomainError::InvalidInput(format!(
                        "Invalid range axis '{name}'"
                    )));
                }
                let mut vals = Vec::new();
                let mut cur = *start;
                while cur <= *stop + 1e-12 {
                    vals.push(serde_json::json!(cur));
                    cur += *step;
                    if vals.len() > 10_000 {
                        break;
                    }
                }
                expanded_axes.push((name.clone(), vals));
            }
        }
    }

    if expanded_axes.is_empty() {
        return Ok((vec![BTreeMap::new()], false));
    }

    match mode {
        OptimizationMode::Grid => {
            let mut combos: Vec<BTreeMap<String, serde_json::Value>> = vec![BTreeMap::new()];
            for (name, values) in &expanded_axes {
                let mut next = Vec::with_capacity(combos.len() * values.len());
                for combo in &combos {
                    for val in values {
                        let mut c = combo.clone();
                        c.insert(name.clone(), val.clone());
                        next.push(c);
                    }
                }
                combos = next;
            }
            let mut truncated = false;
            if let Some(limit) = max_trials {
                if combos.len() > limit {
                    combos.truncate(limit);
                    truncated = true;
                }
            }
            Ok((combos, truncated))
        }
        OptimizationMode::Random => {
            let count = max_trials.unwrap_or(20);
            let mut rng = Pcg64Mcg::new(seed as u128);
            let mut combos = Vec::with_capacity(count);
            for _ in 0..count {
                let mut c = BTreeMap::new();
                for (name, values) in &expanded_axes {
                    let idx = rng.gen_range(0..values.len());
                    c.insert(name.clone(), values[idx].clone());
                }
                combos.push(c);
            }
            Ok((combos, false))
        }
    }
}

pub fn run_parallel_optimization(
    bars: &[MarketBar],
    config: &OptimizationRunConfig,
) -> DomainResult<OptimizationExecutionReport> {
    if bars.is_empty() {
        return Err(DomainError::InvalidInput(
            "Optimization requires non-empty market bars".into(),
        ));
    }
    let (param_combos, truncated) = expand_search_space(
        &config.axes,
        config.mode,
        config.max_trials,
        config.random_seed,
    )?;
    let planned_count = param_combos.len();

    // Run trials in parallel via rayon, preserving deterministic index order
    let raw_outcomes: Vec<(OptimizationTrialLedgerEntry, Option<Vec<f64>>)> = param_combos
        .into_par_iter()
        .enumerate()
        .map(|(idx, overrides)| {
            let trial_number = idx + 1;
            let trial_id = format!("trial_{trial_number:04}");
            let mut merged = config.base_parameters.clone();
            for (k, v) in overrides {
                merged.insert(k, v);
            }
            match execute_single_trial(bars, &config.strategy_key, &merged, &config.engine_config) {
                Ok((metrics, daily_returns)) => {
                    let obj_val = extract_objective(&metrics, config.objective);
                    (
                        OptimizationTrialLedgerEntry {
                            trial_number,
                            trial_id,
                            strategy_key: config.strategy_key.clone(),
                            parameters: merged,
                            status: "completed".to_string(),
                            objective_value: Some(obj_val),
                            metrics: Some(metrics),
                            deflated_sharpe_benchmark: None,
                            deflated_sharpe_probability: None,
                            multiple_testing_adjusted_sharpe_confidence: None,
                            error: None,
                        },
                        Some(daily_returns),
                    )
                }
                Err(err) => (
                    OptimizationTrialLedgerEntry {
                        trial_number,
                        trial_id,
                        strategy_key: config.strategy_key.clone(),
                        parameters: merged,
                        status: "failed".to_string(),
                        objective_value: None,
                        metrics: None,
                        deflated_sharpe_benchmark: None,
                        deflated_sharpe_probability: None,
                        multiple_testing_adjusted_sharpe_confidence: None,
                        error: Some(err.to_string()),
                    },
                    None,
                ),
            }
        })
        .collect();

    let mut ordered_trials: Vec<OptimizationTrialLedgerEntry> = Vec::with_capacity(planned_count);
    let mut return_columns: Vec<Vec<f64>> = Vec::new();
    for (entry, maybe_rets) in raw_outcomes {
        if let Some(rets) = maybe_rets {
            return_columns.push(rets);
        }
        ordered_trials.push(entry);
    }

    let completed_sharpes: Vec<f64> = ordered_trials
        .iter()
        .filter_map(|t| t.metrics.as_ref().map(|m| m.sharpe_ratio))
        .collect();
    let completed_count = completed_sharpes.len();
    let benchmark = expected_maximum_sharpe(&completed_sharpes);

    let mut dsr_values = Vec::new();
    for trial in &mut ordered_trials {
        if let Some(metrics) = &trial.metrics {
            let raw_conf = metrics.probabilistic_sharpe_ratio;
            let raw_p = (1.0 - raw_conf).clamp(0.0, 1.0);
            let adj_conf = 1.0 - (raw_p * (completed_count.max(1) as f64)).min(1.0);
            trial.multiple_testing_adjusted_sharpe_confidence = Some(adj_conf);

            let dsr = deflated_sharpe_probability(
                metrics.sharpe_ratio,
                benchmark,
                metrics.return_observations,
                metrics.return_skewness,
                metrics.return_kurtosis,
                252.0,
            );
            trial.deflated_sharpe_benchmark = Some(benchmark);
            trial.deflated_sharpe_probability = dsr;
            if let Some(val) = dsr {
                dsr_values.push(val);
            }
        }
    }

    let pbo = probability_of_backtest_overfitting(&return_columns, 8);
    let best_dsr = dsr_values.iter().copied().reduce(f64::max);

    let mut warnings = Vec::new();
    if completed_count > 1 {
        let best_bonf = ordered_trials
            .iter()
            .filter_map(|t| t.multiple_testing_adjusted_sharpe_confidence)
            .fold(0.0_f64, f64::max);
        if best_bonf < 0.95 {
            warnings.push(
                "No trial reached 95% Sharpe confidence after Bonferroni multiple-testing \
                 adjustment; treat the ranking as exploratory."
                    .into(),
            );
        }
    }
    if best_dsr.is_some_and(|v| v < 0.95) {
        warnings.push(
            "No trial reached 95% Deflated Sharpe probability after accounting for the \
             full search and non-normal returns."
                .into(),
        );
    }
    if pbo.probability.is_some_and(|p| p >= 0.5) {
        warnings.push(
            "CSCV estimates at least 50% probability of backtest overfitting; the selected \
             configuration is not robust evidence."
                .into(),
        );
    }

    let mut ranked_trials: Vec<OptimizationTrialLedgerEntry> = ordered_trials
        .iter()
        .filter(|t| t.status == "completed" && t.objective_value.is_some())
        .cloned()
        .collect();
    ranked_trials.sort_by(|a, b| {
        let va = a.objective_value.unwrap_or(f64::NEG_INFINITY);
        let vb = b.objective_value.unwrap_or(f64::NEG_INFINITY);
        match config.direction {
            OptimizationDirection::Maximize => vb.total_cmp(&va),
            OptimizationDirection::Minimize => va.total_cmp(&vb),
        }
    });

    let research_validation = OptimizationResearchValidation {
        trial_ledger: TrialLedgerSummary {
            planned: planned_count,
            attempted: ordered_trials.len(),
            completed: completed_count,
            failed: ordered_trials.len().saturating_sub(completed_count),
            complete: ordered_trials.len() == planned_count,
        },
        deflated_sharpe: DeflatedSharpeSummary {
            status: if dsr_values.is_empty() {
                "insufficient_data".to_string()
            } else {
                "estimated".to_string()
            },
            selection_hurdle_annualized: benchmark,
            best_probability: best_dsr,
            trial_count: completed_count,
        },
        pbo,
    };

    Ok(OptimizationExecutionReport {
        strategy_key: config.strategy_key.clone(),
        objective: config.objective,
        direction: config.direction,
        mode: config.mode,
        trial_count: planned_count,
        completed_trial_count: completed_count,
        truncated,
        ordered_trials,
        ranked_trials,
        research_validation,
        warnings,
    })
}

fn execute_single_trial(
    bars: &[MarketBar],
    strategy_key: &str,
    params: &BTreeMap<String, serde_json::Value>,
    engine_config: &BacktestEngineConfig,
) -> DomainResult<(PerformanceMetrics, Vec<f64>)> {
    let mut strategy = build_strategy_by_key(strategy_key, params)?;
    let mut engine = BacktestEngine::new(engine_config.clone())?;
    let result = engine.run(bars, strategy.as_mut());
    let metrics = calculate_metrics(
        &result.equity,
        &result.trades,
        engine_config.initial_cash,
        None,
        result.total_interest_earned,
    );
    let daily_returns: Vec<f64> = result
        .equity
        .windows(2)
        .filter_map(|w| {
            if w[0].equity != 0.0 && w[0].equity.is_finite() && w[1].equity.is_finite() {
                Some((w[1].equity - w[0].equity) / w[0].equity)
            } else {
                None
            }
        })
        .collect();
    Ok((metrics, daily_returns))
}

fn extract_objective(metrics: &PerformanceMetrics, objective: OptimizationObjective) -> f64 {
    match objective {
        OptimizationObjective::SharpeRatio => metrics.sharpe_ratio,
        OptimizationObjective::TotalReturn => metrics.total_return,
        OptimizationObjective::MaxDrawdown => metrics.max_drawdown,
        OptimizationObjective::MarRatio => metrics.mar_ratio,
    }
}

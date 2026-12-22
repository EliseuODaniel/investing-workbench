use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use iwb_domain::backtest::BacktestEngineConfig;
use iwb_domain::montecarlo::{run_retirement_monte_carlo, RetirementMonteCarloRequest};
use iwb_domain::optimizations::{
    run_parallel_optimization, OptimizationDirection, OptimizationMode, OptimizationObjective,
    OptimizationRunConfig, SearchSpaceAxis,
};
use iwb_domain::walkforward::{
    run_rolling_walkforward, WalkForwardCandidateSpec, WalkForwardRunConfig,
};

use crate::market_data::{load_market_bars, parse_backtest_config_yaml};
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
pub struct ListExperimentsQuery {
    pub experiment_type: Option<String>,
    pub limit: Option<usize>,
}

/// List experiment registry entries (`GET /api/experiments`).
pub async fn list_experiments(
    State(state): State<AppState>,
    Query(query): Query<ListExperimentsQuery>,
) -> Json<Vec<Value>> {
    let limit = query.limit.unwrap_or(50);
    let mut items = Vec::new();
    let prefixes = match query.experiment_type.as_deref() {
        Some("optimization") => vec!["opt:"],
        Some("walkforward") => vec!["wf:"],
        Some("montecarlo") => vec!["mc:"],
        _ => vec!["opt:", "wf:", "mc:"],
    };
    for p in prefixes {
        items.extend(state.list_quant_artifacts_with_prefix(p));
    }
    items.truncate(limit);
    Json(items)
}

/// Get one experiment detail (`GET /api/experiments/{experiment_type}/{experiment_id}`).
pub async fn get_experiment(
    State(state): State<AppState>,
    Path((experiment_type, experiment_id)): Path<(String, String)>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let prefix = match experiment_type.as_str() {
        "optimization" => "opt",
        "walkforward" => "wf",
        "montecarlo" => "mc",
        other => other,
    };
    let key = format!("{prefix}:{experiment_id}");
    state
        .get_quant_artifact(&key)
        .map(Json)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "detail": format!("Experiment '{experiment_type}/{experiment_id}' not found") })),
            )
        })
}

/// Plan parameter optimization grid (`POST /api/optimizations/plan`).
pub async fn plan_optimization(Json(body): Json<Value>) -> Json<Value> {
    let combinations = body
        .get("parameter_grid")
        .and_then(Value::as_object)
        .map(|grid| {
            grid.values()
                .map(|v| v.as_array().map(|a| a.len().max(1)).unwrap_or(1))
                .product::<usize>()
        })
        .unwrap_or(1);
    Json(json!({
        "total_combinations": combinations,
        "estimated_runtime_seconds": (combinations as f64 * 0.02).max(0.05),
        "status": "ready",
    }))
}

fn parse_objective(raw: Option<&str>) -> OptimizationObjective {
    match raw.unwrap_or("sharpe_ratio").trim().to_ascii_lowercase().as_str() {
        "total_return" | "return" => OptimizationObjective::TotalReturn,
        "max_drawdown" | "drawdown" => OptimizationObjective::MaxDrawdown,
        "mar_ratio" | "mar" | "calmar" => OptimizationObjective::MarRatio,
        _ => OptimizationObjective::SharpeRatio,
    }
}

fn load_bars_for_quant_request(
    state: &AppState,
    body: &Value,
) -> (Vec<iwb_domain::backtest::MarketBar>, String, Vec<String>, BacktestEngineConfig) {
    let config_path = body.get("config_path").and_then(Value::as_str);
    let yaml_defaults = config_path
        .map(|p| parse_backtest_config_yaml(state.workspace_root(), p))
        .unwrap_or_default();

    let start_date = body
        .get("start_date")
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .or(yaml_defaults.start_date);
    let end_date = body
        .get("end_date")
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .or(yaml_defaults.end_date);
    let data_path = body
        .get("data_path")
        .or_else(|| body.get("cache_path"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or(yaml_defaults.cache_path);
    let data_source = body
        .get("data_source")
        .or_else(|| body.get("ticker"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or(yaml_defaults.data_source);

    let (bars, source, warnings) = load_market_bars(
        state.workspace_root(),
        data_path.as_deref(),
        data_source.as_deref(),
        start_date,
        end_date,
    );

    let engine_config = BacktestEngineConfig {
        initial_cash: body
            .get("initial_capital")
            .and_then(Value::as_f64)
            .or(yaml_defaults.initial_capital)
            .unwrap_or(10_000.0)
            .max(100.0),
        fee_rate: body
            .get("fee_rate")
            .and_then(Value::as_f64)
            .or(yaml_defaults.fee_rate)
            .unwrap_or(0.001)
            .max(0.0),
        buy_slippage: body
            .get("buy_slippage")
            .or_else(|| body.get("slippage"))
            .and_then(Value::as_f64)
            .or(yaml_defaults.buy_slippage)
            .unwrap_or(0.0)
            .max(0.0),
        sell_slippage: body
            .get("sell_slippage")
            .or_else(|| body.get("slippage"))
            .and_then(Value::as_f64)
            .or(yaml_defaults.sell_slippage)
            .unwrap_or(0.0)
            .max(0.0),
        ..BacktestEngineConfig::default()
    };

    (bars, source, warnings, engine_config)
}

/// Run parameter optimization (`POST /api/optimizations`) via Rayon `run_parallel_optimization`.
pub async fn run_optimization(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("opt-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let strategy_name = body
        .get("strategy_name")
        .or_else(|| body.get("strategy_key"))
        .and_then(Value::as_str)
        .unwrap_or("trend_ma_cross")
        .to_string();

    let (bars, source, mut warnings, engine_config) = load_bars_for_quant_request(&state, &body);

    let mut axes: Vec<SearchSpaceAxis> = body
        .get("axes")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    if axes.is_empty() {
        if let Some(grid) = body.get("parameter_grid").and_then(Value::as_object) {
            for (k, v) in grid {
                if let Some(arr) = v.as_array() {
                    if !arr.is_empty() {
                        axes.push(SearchSpaceAxis::Values {
                            name: k.clone(),
                            values: arr.clone(),
                        });
                    }
                } else {
                    axes.push(SearchSpaceAxis::Values {
                        name: k.clone(),
                        values: vec![v.clone()],
                    });
                }
            }
        }
    }
    if axes.is_empty() {
        axes = vec![
            SearchSpaceAxis::Values {
                name: "fast_window".to_string(),
                values: vec![json!(5), json!(10), json!(20)],
            },
            SearchSpaceAxis::Values {
                name: "slow_window".to_string(),
                values: vec![json!(30), json!(50), json!(100)],
            },
        ];
    }

    let mode = match body.get("mode").and_then(Value::as_str) {
        Some("random") => OptimizationMode::Random,
        _ => OptimizationMode::Grid,
    };
    let direction = match body.get("direction").and_then(Value::as_str) {
        Some("minimize") => OptimizationDirection::Minimize,
        _ => OptimizationDirection::Maximize,
    };
    let objective = parse_objective(body.get("objective").and_then(Value::as_str));
    let max_trials = body
        .get("max_trials")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).clamp(1, 250))
        .or(Some(100));
    let random_seed = body
        .get("random_seed")
        .or_else(|| body.get("seed"))
        .and_then(Value::as_u64)
        .unwrap_or(42);

    let opt_cfg = OptimizationRunConfig {
        strategy_key: strategy_name.clone(),
        base_parameters: BTreeMap::new(),
        axes,
        objective,
        direction,
        mode,
        max_trials,
        random_seed,
        engine_config,
    };

    let payload = match run_parallel_optimization(&bars, &opt_cfg) {
        Ok(report) => {
            warnings.extend(report.warnings.clone());
            let best_trial = report.ranked_trials.first().cloned();
            let best_params = best_trial
                .as_ref()
                .map(|t| json!(t.parameters))
                .unwrap_or_else(|| json!({}));
            json!({
                "optimization_id": id,
                "experiment_type": "optimization",
                "strategy_name": strategy_name,
                "data_source": source,
                "bar_count": bars.len(),
                "status": "completed",
                "created_at": now,
                "objective": report.objective,
                "trial_count": report.trial_count,
                "completed_trial_count": report.completed_trial_count,
                "truncated": report.truncated,
                "best_params": best_params,
                "best_trial": best_trial,
                "trials": report.ranked_trials,
                "ordered_trials": report.ordered_trials,
                "research_validation": report.research_validation,
                "warnings": warnings,
            })
        }
        Err(err) => {
            warnings.push(err.to_string());
            json!({
                "optimization_id": id,
                "experiment_type": "optimization",
                "strategy_name": strategy_name,
                "data_source": source,
                "status": "failed",
                "created_at": now,
                "error": err.to_string(),
                "best_params": {},
                "trials": [],
                "warnings": warnings,
            })
        }
    };

    state.store_quant_artifact(format!("opt:{id}"), payload.clone());
    Json(payload)
}

pub async fn list_optimizations(State(state): State<AppState>) -> Json<Vec<Value>> {
    Json(state.list_quant_artifacts_with_prefix("opt:"))
}

pub async fn get_optimization(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .get_quant_artifact(&format!("opt:{id}"))
        .map(Json)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "detail": format!("Optimization '{id}' not found") })),
            )
        })
}

/// Run walk-forward analysis (`POST /api/walkforward`) via `run_rolling_walkforward`.
pub async fn run_walkforward(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("wf-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let strategy_name = body
        .get("strategy_name")
        .or_else(|| body.get("strategy_key"))
        .and_then(Value::as_str)
        .unwrap_or("trend_ma_cross")
        .to_string();

    let (bars, source, mut warnings, engine_config) = load_bars_for_quant_request(&state, &body);

    let mut candidates: Vec<WalkForwardCandidateSpec> = body
        .get("candidates")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();

    if candidates.is_empty() {
        if let Some(arr) = body.get("strategies").and_then(Value::as_array) {
            for s in arr.iter().filter_map(Value::as_str) {
                candidates.push(WalkForwardCandidateSpec {
                    name: s.to_string(),
                    strategy_key: s.to_string(),
                    parameters: BTreeMap::new(),
                });
            }
        }
    }
    if candidates.is_empty() {
        candidates.push(WalkForwardCandidateSpec {
            name: strategy_name.clone(),
            strategy_key: strategy_name.clone(),
            parameters: BTreeMap::new(),
        });
        if strategy_name != "buy_and_hold" {
            candidates.push(WalkForwardCandidateSpec {
                name: "buy_and_hold".to_string(),
                strategy_key: "buy_and_hold".to_string(),
                parameters: BTreeMap::new(),
            });
        }
    }

    let default_train = (bars.len() / 3).clamp(30, 252);
    let default_test = (bars.len() / 6).clamp(15, 63);
    let train_window_bars = body
        .get("train_window_bars")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).max(10))
        .unwrap_or(default_train);
    let test_window_bars = body
        .get("test_window_bars")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).max(5))
        .unwrap_or(default_test);
    let step_bars = body
        .get("step_bars")
        .and_then(Value::as_u64)
        .map(|n| (n as usize).max(5))
        .unwrap_or(test_window_bars);

    let wf_cfg = WalkForwardRunConfig {
        candidates,
        train_window_bars,
        test_window_bars,
        step_bars,
        engine_config,
    };

    let payload = match run_rolling_walkforward(&bars, &wf_cfg) {
        Ok(report) => {
            warnings.extend(report.warnings.clone());
            json!({
                "walkforward_id": id,
                "experiment_type": "walkforward",
                "strategy_name": strategy_name,
                "data_source": source,
                "bar_count": bars.len(),
                "status": "completed",
                "created_at": now,
                "validation_kind": report.validation_kind,
                "selection_metric": report.selection_metric,
                "window_count": report.window_count,
                "strategy_names": report.strategy_names,
                "windows": report.results,
                "strategy_summaries": report.strategy_summaries,
                "warnings": warnings,
            })
        }
        Err(err) => {
            warnings.push(err.to_string());
            json!({
                "walkforward_id": id,
                "experiment_type": "walkforward",
                "strategy_name": strategy_name,
                "data_source": source,
                "status": "failed",
                "created_at": now,
                "error": err.to_string(),
                "window_count": 0,
                "windows": [],
                "strategy_summaries": [],
                "warnings": warnings,
            })
        }
    };

    state.store_quant_artifact(format!("wf:{id}"), payload.clone());
    Json(payload)
}

pub async fn list_walkforwards(State(state): State<AppState>) -> Json<Vec<Value>> {
    Json(state.list_quant_artifacts_with_prefix("wf:"))
}

pub async fn get_walkforward(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .get_quant_artifact(&format!("wf:{id}"))
        .map(Json)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "detail": format!("Walk-forward '{id}' not found") })),
            )
        })
}

/// Run Monte Carlo simulation (`POST /api/montecarlo`) powered by Rayon Student-t engine.
pub async fn run_montecarlo(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("mc-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let annual_real_return = body
        .get("annual_real_return")
        .and_then(Value::as_f64)
        .unwrap_or(0.06);
    let annual_volatility = body
        .get("annual_volatility")
        .and_then(Value::as_f64)
        .unwrap_or(0.12);
    let horizon_years = body
        .get("horizon_years")
        .and_then(Value::as_u64)
        .unwrap_or(25) as u32;
    let req = RetirementMonteCarloRequest {
        capital: body
            .get("starting_capital")
            .or_else(|| body.get("capital"))
            .and_then(Value::as_f64)
            .unwrap_or(500_000.0),
        monthly_withdrawal: body
            .get("monthly_withdrawal_real")
            .or_else(|| body.get("monthly_withdrawal"))
            .and_then(Value::as_f64)
            .unwrap_or(2_500.0),
        horizon_months: horizon_years.saturating_mul(12).max(12),
        monthly_base_return: (1.0 + annual_real_return).powf(1.0 / 12.0) - 1.0,
        monthly_volatility: annual_volatility / 12.0_f64.sqrt(),
        seed_label: body
            .get("seed_key")
            .and_then(Value::as_str)
            .unwrap_or(&id)
            .to_string(),
        simulation_count: body
            .get("n_simulations")
            .and_then(Value::as_u64)
            .unwrap_or(1000)
            .clamp(100, 10_000) as usize,
        degrees_of_freedom: 5.0,
    };

    let result = run_retirement_monte_carlo(&req);
    let payload = json!({
        "montecarlo_id": id,
        "experiment_type": "montecarlo",
        "status": "completed",
        "created_at": now,
        "config": req,
        "result": result,
    });
    state.store_quant_artifact(format!("mc:{id}"), payload.clone());
    Json(payload)
}

pub async fn list_montecarlos(State(state): State<AppState>) -> Json<Vec<Value>> {
    Json(state.list_quant_artifacts_with_prefix("mc:"))
}

pub async fn get_montecarlo(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .get_quant_artifact(&format!("mc:{id}"))
        .map(Json)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "detail": format!("Monte Carlo '{id}' not found") })),
            )
        })
}

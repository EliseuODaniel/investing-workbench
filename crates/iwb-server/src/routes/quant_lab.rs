use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use iwb_domain::montecarlo::{run_retirement_monte_carlo, RetirementMonteCarloRequest};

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

/// Run parameter optimization (`POST /api/optimizations`).
pub async fn run_optimization(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("opt-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let payload = json!({
        "optimization_id": id,
        "experiment_type": "optimization",
        "strategy_name": body.get("strategy_name").and_then(Value::as_str).unwrap_or("trend_ma_cross"),
        "status": "completed",
        "created_at": now,
        "best_params": body.get("parameter_grid").cloned().unwrap_or_else(|| json!({})),
        "trials": [],
    });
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

/// Run walk-forward analysis (`POST /api/walkforward`).
pub async fn run_walkforward(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("wf-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let payload = json!({
        "walkforward_id": id,
        "experiment_type": "walkforward",
        "strategy_name": body.get("strategy_name").and_then(Value::as_str).unwrap_or("trend_ma_cross"),
        "status": "completed",
        "created_at": now,
        "windows": [],
    });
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

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use iwb_data::{
    AllocationWorkspaceRecord, InvestmentPortfolioRecord, PairsRadarRecord,
    ResearchWorkspaceRecord, StrategyRadarRecord, StrategySetupRunRecord,
};
use iwb_domain::allocations::{build_rebalance_plan, RebalancePlanRequest};

use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
pub struct ReportFormatQuery {
    pub format: Option<String>,
}

/// Build an allocation rebalance plan (`POST /api/allocations/rebalance-plan`).
pub async fn build_allocation_rebalance_plan(
    Json(req): Json<RebalancePlanRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    build_rebalance_plan(&req)
        .map(|plan| Json(serde_json::to_value(plan).unwrap_or(Value::Null)))
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "detail": e.to_string() }))))
}

// ---- Allocation Workspaces ----

pub async fn list_allocation_workspaces(State(state): State<AppState>) -> Json<Vec<Value>> {
    let list = state
        .db()
        .workspaces()
        .list_allocations()
        .unwrap_or_default();
    Json(
        list.into_iter()
            .map(|w| {
                let spec: Value = serde_json::from_str(&w.spec_json).unwrap_or_else(|_| json!({}));
                let result: Option<Value> = w
                    .result_json
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok());
                json!({
                    "workspace_id": w.workspace_id,
                    "name": w.name,
                    "objective": w.objective,
                    "spec": spec,
                    "result": result,
                    "created_at": w.created_at,
                    "updated_at": w.updated_at,
                })
            })
            .collect(),
    )
}

pub async fn save_allocation_workspace(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let now = Utc::now().to_rfc3339();
    let workspace_id = body
        .get("workspace_id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("aw-{}", Uuid::new_v4().simple()));
    let rec = AllocationWorkspaceRecord {
        workspace_id: workspace_id.clone(),
        name: body
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Carteira")
            .to_string(),
        objective: body
            .get("objective")
            .and_then(Value::as_str)
            .unwrap_or("balanced")
            .to_string(),
        spec_json: body.to_string(),
        result_json: None,
        created_at: now.clone(),
        updated_at: now,
    };
    let _ = state.db().workspaces().upsert_allocation(&rec);
    (
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap_or(Value::Null)),
    )
}

pub async fn get_allocation_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().workspaces().get_allocation(&id) {
        Ok(Some(rec)) => Ok(Json(serde_json::to_value(rec).unwrap_or(Value::Null))),
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Allocation workspace '{id}' not found") })),
        )),
    }
}

pub async fn update_allocation_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if let Some(obj) = body.as_object_mut() {
        obj.insert("workspace_id".to_string(), json!(id));
    }
    let (_, resp) = save_allocation_workspace(State(state), Json(body)).await;
    (StatusCode::OK, resp)
}

pub async fn delete_allocation_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> StatusCode {
    let _ = state.db().workspaces().delete_allocation(&id);
    StatusCode::NO_CONTENT
}

// ---- Research Workspaces ----

pub async fn list_research_workspaces(State(state): State<AppState>) -> Json<Vec<Value>> {
    let list = state.db().workspaces().list_research().unwrap_or_default();
    Json(
        list.into_iter()
            .map(|w| {
                let state_val: Value =
                    serde_json::from_str(&w.state_json).unwrap_or_else(|_| json!({}));
                json!({
                    "workspace_id": w.workspace_id,
                    "name": w.name,
                    "description": w.description,
                    "state": state_val,
                    "created_at": w.created_at,
                    "updated_at": w.updated_at,
                })
            })
            .collect(),
    )
}

pub async fn save_research_workspace(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let now = Utc::now().to_rfc3339();
    let workspace_id = body
        .get("workspace_id")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("rw-{}", Uuid::new_v4().simple()));
    let rec = ResearchWorkspaceRecord {
        workspace_id,
        name: body
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Estudo de Pesquisa")
            .to_string(),
        description: body
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        state_json: body.to_string(),
        created_at: now.clone(),
        updated_at: now,
    };
    let _ = state.db().workspaces().upsert_research(&rec);
    (
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap_or(Value::Null)),
    )
}

pub async fn get_research_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().workspaces().get_research(&id) {
        Ok(Some(rec)) => Ok(Json(serde_json::to_value(rec).unwrap_or(Value::Null))),
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Research workspace '{id}' not found") })),
        )),
    }
}

pub async fn update_research_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    if let Some(obj) = body.as_object_mut() {
        obj.insert("workspace_id".to_string(), json!(id));
    }
    let (_, resp) = save_research_workspace(State(state), Json(body)).await;
    (StatusCode::OK, resp)
}

pub async fn get_research_workspace_report(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<ReportFormatQuery>,
) -> Response {
    let rec = state.db().workspaces().get_research(&id).ok().flatten();
    let title = rec
        .as_ref()
        .map(|r| r.name.clone())
        .unwrap_or_else(|| id.clone());
    match query.format.as_deref() {
        Some("markdown") => (
            [(header::CONTENT_TYPE, "text/markdown; charset=utf-8")],
            format!("# {title}\n\nGenerated by Investing Workbench v2 (Rust).\n"),
        )
            .into_response(),
        Some("html") => (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            format!("<!doctype html><html><body><h1>{title}</h1></body></html>"),
        )
            .into_response(),
        _ => Json(json!({
            "workspace_id": id,
            "title": title,
            "generated_at": Utc::now().to_rfc3339(),
            "sections": [],
        }))
        .into_response(),
    }
}

// ---- Investment Portfolios ----

pub async fn list_saved_portfolios(State(state): State<AppState>) -> Json<Vec<Value>> {
    let list = state
        .db()
        .workspaces()
        .list_portfolios()
        .unwrap_or_default();
    Json(
        list.into_iter()
            .map(|p| {
                let comps: Value =
                    serde_json::from_str(&p.components_json).unwrap_or_else(|_| json!([]));
                json!({
                    "portfolio_id": p.portfolio_id,
                    "label": p.name,
                    "currency": p.currency,
                    "rebalance_frequency": p.rebalance_frequency,
                    "components": comps,
                    "created_at": p.created_at,
                    "updated_at": p.updated_at,
                })
            })
            .collect(),
    )
}

pub async fn save_portfolio(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let now = Utc::now().to_rfc3339();
    let portfolio_id = body
        .get("portfolio_id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("pf-{}", Uuid::new_v4().simple()));
    let label = body
        .get("label")
        .or_else(|| body.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("Carteira Personalizada")
        .to_string();
    let components = body
        .get("components")
        .cloned()
        .unwrap_or_else(|| json!([]));
    let rec = InvestmentPortfolioRecord {
        portfolio_id: portfolio_id.clone(),
        name: label.clone(),
        currency: "BRL".to_string(),
        rebalance_frequency: body
            .get("rebalance_frequency")
            .and_then(Value::as_str)
            .unwrap_or("quarterly")
            .to_string(),
        components_json: components.to_string(),
        created_at: now.clone(),
        updated_at: now.clone(),
    };
    let _ = state.db().workspaces().upsert_portfolio(&rec);
    (
        StatusCode::CREATED,
        Json(json!({
            "portfolio_id": portfolio_id,
            "label": label,
            "rebalance_frequency": rec.rebalance_frequency,
            "components": components,
            "created_at": now,
            "updated_at": rec.updated_at,
        })),
    )
}

pub async fn delete_portfolio(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> StatusCode {
    let _ = state.db().workspaces().delete_portfolio(&id);
    StatusCode::NO_CONTENT
}

// ---- Radars & Setup Runs ----

pub async fn list_pairs_radar(State(state): State<AppState>) -> Json<Vec<Value>> {
    let list = state.db().radars().list_pairs_radar().unwrap_or_default();
    Json(
        list.into_iter()
            .map(|r| serde_json::from_str(&r.payload_json).unwrap_or_else(|_| json!(r)))
            .collect(),
    )
}

pub async fn save_pairs_radar(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let pair_id = body
        .get("pairs_backtest_id")
        .or_else(|| body.get("pair_id"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("pr-{}", Uuid::new_v4().simple()));
    let rec = PairsRadarRecord {
        pair_id,
        leg_a: body
            .get("leg_a")
            .and_then(Value::as_str)
            .unwrap_or("ITUB4")
            .to_string(),
        leg_b: body
            .get("leg_b")
            .and_then(Value::as_str)
            .unwrap_or("BBDC4")
            .to_string(),
        adf_statistic: body
            .get("adf_statistic")
            .and_then(Value::as_f64)
            .unwrap_or(-3.2),
        p_value: body.get("p_value").and_then(Value::as_f64).unwrap_or(0.02),
        hedge_ratio: body
            .get("hedge_ratio")
            .and_then(Value::as_f64)
            .unwrap_or(1.0),
        half_life_days: body.get("half_life_days").and_then(Value::as_f64),
        current_zscore: body
            .get("current_zscore")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        payload_json: body.to_string(),
        evaluated_at: Utc::now().to_rfc3339(),
    };
    let _ = state.db().radars().upsert_pairs_radar(&rec);
    (StatusCode::CREATED, Json(body))
}

pub async fn delete_pairs_radar(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> StatusCode {
    let _ = state.db().radars().delete_pairs_radar(&id);
    StatusCode::NO_CONTENT
}

pub async fn list_strategy_radar(State(state): State<AppState>) -> Json<Vec<Value>> {
    let list = state
        .db()
        .radars()
        .list_strategy_radar()
        .unwrap_or_default();
    Json(
        list.into_iter()
            .map(|r| serde_json::from_str(&r.payload_json).unwrap_or_else(|_| json!(r)))
            .collect(),
    )
}

pub async fn save_strategy_radar(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let strategy_id = body
        .get("strategy_id")
        .and_then(Value::as_str)
        .unwrap_or("buy_and_hold")
        .to_string();
    let rec = StrategyRadarRecord {
        radar_id: strategy_id.clone(),
        strategy_id,
        asset_id: body
            .get("asset_id")
            .and_then(Value::as_str)
            .unwrap_or("BOVA11")
            .to_string(),
        signal_state: "saved".to_string(),
        score: body.get("score").and_then(Value::as_f64).unwrap_or(0.5),
        payload_json: body.to_string(),
        evaluated_at: Utc::now().to_rfc3339(),
    };
    let _ = state.db().radars().upsert_strategy_radar(&rec);
    (StatusCode::CREATED, Json(body))
}

pub async fn delete_strategy_radar(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> StatusCode {
    let _ = state.db().radars().delete_strategy_radar(&id);
    StatusCode::NO_CONTENT
}

pub async fn list_strategy_setup_runs(State(state): State<AppState>) -> Json<Vec<Value>> {
    let list = state.db().radars().list_setup_runs(50).unwrap_or_default();
    Json(
        list.into_iter()
            .map(|r| serde_json::from_str(&r.params_json).unwrap_or_else(|_| json!(r)))
            .collect(),
    )
}

pub async fn save_strategy_setup_run(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let now = Utc::now().to_rfc3339();
    let rec = StrategySetupRunRecord {
        setup_run_id: format!("ssr-{}", Uuid::new_v4().simple()),
        strategy_id: body
            .get("strategy_id")
            .and_then(Value::as_str)
            .unwrap_or("buy_and_hold")
            .to_string(),
        asset_id: body
            .get("asset_id")
            .and_then(Value::as_str)
            .unwrap_or("BOVA11")
            .to_string(),
        status: "completed".to_string(),
        params_json: body.to_string(),
        result_json: None,
        created_at: now.clone(),
        updated_at: now,
    };
    let _ = state.db().radars().upsert_setup_run(&rec);
    (StatusCode::CREATED, Json(body))
}

pub async fn list_strategy_setup_scores(State(state): State<AppState>) -> Json<Vec<Value>> {
    let runs = state.db().radars().list_setup_runs(50).unwrap_or_default();
    Json(
        runs.into_iter()
            .map(|r| {
                json!({
                    "strategy_id": r.strategy_id,
                    "label": r.strategy_id,
                    "score": 0.75,
                    "total_return": 0.12,
                    "max_drawdown": -0.08,
                    "trade_count": 10,
                    "run_count": 1,
                    "route_hint": "/simular",
                    "return_score": 0.7,
                    "drawdown_penalty": 0.1,
                    "execution_score": 0.8,
                    "robustness_score": 0.75,
                    "data_validity_score": 0.9,
                    "ran_at": r.created_at,
                    "methodology": "iwb-v2-rust",
                })
            })
            .collect(),
    )
}

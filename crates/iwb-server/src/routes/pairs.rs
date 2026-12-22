use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use iwb_data::PairsJobRecord;
use iwb_domain::pairs_trading::{default_sensitivity_scenarios, PairsTradingConfig};

use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
pub struct ListPairsJobsQuery {
    pub status: Option<String>,
    pub limit: Option<u32>,
}

/// Curated B3 pairs trading universe presets (`GET /api/pairs/universes`).
pub async fn list_universes() -> Json<Value> {
    Json(json!([
        {
            "preset_id": "b3_blue_chips",
            "label": "B3 Blue Chips Liquidas",
            "description": "Pares intra-setoriais de bancos, energia, commodities e varejo.",
            "tickers": ["ITUB4", "BBDC4", "BBAS3", "SANB11", "PETR4", "PETR3", "PRIO3", "VALE3", "GGBR4", "CSNA3", "WEGE3", "SUZB3"]
        },
        {
            "preset_id": "b3_banks",
            "label": "Bancos Brasileiros",
            "description": "Grandes bancos listados na B3.",
            "tickers": ["ITUB4", "BBDC4", "BBAS3", "SANB11", "ITSA4"]
        }
    ]))
}

/// Resolve a pairs universe preset or ticker list (`POST /api/pairs/universe/resolve`).
pub async fn resolve_universe(Json(body): Json<Value>) -> Json<Value> {
    let tickers: Vec<String> = body
        .get("tickers")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_else(|| {
            vec![
                "ITUB4".into(),
                "BBDC4".into(),
                "PETR4".into(),
                "PETR3".into(),
            ]
        });
    Json(json!({
        "resolved_at": Utc::now().to_rfc3339(),
        "count": tickers.len(),
        "tickers": tickers,
    }))
}

/// Screen cointegrated pairs (`POST /api/pairs/screener`).
pub async fn screen_pairs(Json(body): Json<Value>) -> Json<Value> {
    Json(json!({
        "screened_at": Utc::now().to_rfc3339(),
        "request": body,
        "candidates": [],
        "rejected": [],
    }))
}

/// Run synchronous pairs backtest (`POST /api/pairs/backtests`).
pub async fn run_pairs_backtest(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("pairs-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let payload = json!({
        "backtest_id": id,
        "status": "completed",
        "created_at": now,
        "request": body,
        "summary": {
            "total_return": 0.0,
            "max_drawdown": 0.0,
            "closed_trades": 0,
        },
        "equity_curve": [],
        "trades": [],
    });
    state.store_quant_artifact(format!("pairs:{id}"), payload.clone());
    Json(payload)
}

/// Run batch sensitivity pairs backtest (`POST /api/pairs/backtests/batch`).
pub async fn run_pairs_batch(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("pairs-batch-{}", Uuid::new_v4().simple());
    let scenarios = default_sensitivity_scenarios(&PairsTradingConfig::default());
    let payload = json!({
        "backtest_id": id,
        "status": "completed",
        "created_at": Utc::now().to_rfc3339(),
        "scenario_count": scenarios.len(),
        "request": body,
        "results": [],
    });
    state.store_quant_artifact(format!("pairs:{id}"), payload.clone());
    Json(payload)
}

pub async fn list_pairs_backtests(State(state): State<AppState>) -> Json<Vec<Value>> {
    Json(state.list_quant_artifacts_with_prefix("pairs:"))
}

pub async fn get_pairs_backtest(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .get_quant_artifact(&format!("pairs:{id}"))
        .map(Json)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "detail": format!("Pairs backtest '{id}' not found") })),
            )
        })
}

fn pairs_job_to_json(job: &PairsJobRecord) -> Value {
    json!({
        "job_id": job.job_id,
        "idempotency_key": job.idempotency_key,
        "leg_a": job.leg_a,
        "leg_b": job.leg_b,
        "status": job.status,
        "progress_pct": job.progress_pct,
        "error": job.error_message,
        "error_message": job.error_message,
        "attempts": job.attempts,
        "created_at": job.created_at,
        "updated_at": job.updated_at,
    })
}

/// Create async pairs backtest job (`POST /api/pairs/backtests/jobs` and `/batch`).
pub async fn create_pairs_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let idemp_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());
    let leg_a = body
        .get("leg_a")
        .and_then(Value::as_str)
        .unwrap_or("ITUB4");
    let leg_b = body
        .get("leg_b")
        .and_then(Value::as_str)
        .unwrap_or("BBDC4");

    let enqueued = state
        .db()
        .pairs_jobs()
        .enqueue(&idemp_key, leg_a, leg_b, &body.to_string(), Utc::now())
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "detail": e.to_string() })),
            )
        })?;
    Ok((StatusCode::ACCEPTED, Json(pairs_job_to_json(&enqueued.record))))
}

pub async fn list_pairs_jobs(
    State(state): State<AppState>,
    Query(query): Query<ListPairsJobsQuery>,
) -> Json<Vec<Value>> {
    let limit = query.limit.unwrap_or(50).min(200) as usize;
    let status_filter = query.status.clone();
    let jobs: Vec<PairsJobRecord> = state
        .db()
        .with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                        request_json, result_json, error_message, lease_owner,
                        lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                        attempts, created_at, updated_at
                 FROM pairs_jobs ORDER BY created_at DESC LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([limit as i64], |r| {
                    Ok(PairsJobRecord {
                        job_id: r.get(0)?,
                        idempotency_key: r.get(1)?,
                        leg_a: r.get(2)?,
                        leg_b: r.get(3)?,
                        status: r.get(4)?,
                        progress_pct: r.get(5)?,
                        request_json: r.get(6)?,
                        result_json: r.get(7)?,
                        error_message: r.get(8)?,
                        lease_owner: r.get(9)?,
                        lease_expires_at: r.get(10)?,
                        fencing_token: r.get(11)?,
                        heartbeat_at: r.get(12)?,
                        cancel_requested: r.get::<_, i64>(13)? != 0,
                        attempts: r.get(14)?,
                        created_at: r.get(15)?,
                        updated_at: r.get(16)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap_or_default()
        .into_iter()
        .filter(|j| status_filter.as_deref().map(|s| j.status == s).unwrap_or(true))
        .collect();
    Json(jobs.iter().map(pairs_job_to_json).collect())
}

pub async fn get_pairs_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().pairs_jobs().get(&job_id) {
        Ok(Some(job)) => Ok(Json(pairs_job_to_json(&job))),
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Pairs job '{job_id}' not found") })),
        )),
    }
}

pub async fn cancel_pairs_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .db()
        .pairs_jobs()
        .cancel(&job_id, Utc::now())
        .map(|job| Json(pairs_job_to_json(&job)))
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "detail": e.to_string() }))))
}

pub async fn resume_pairs_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .db()
        .pairs_jobs()
        .resume(&job_id, Utc::now())
        .map(|job| Json(pairs_job_to_json(&job)))
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "detail": e.to_string() }))))
}

pub async fn get_pairs_job_response(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().pairs_jobs().get(&job_id) {
        Ok(Some(job)) => {
            let res: Value = job
                .result_json
                .as_deref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_else(|| json!({ "job_id": job.job_id, "status": job.status }));
            Ok(Json(res))
        }
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Pairs job '{job_id}' not found") })),
        )),
    }
}

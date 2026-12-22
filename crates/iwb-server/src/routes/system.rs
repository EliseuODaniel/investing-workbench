use axum::extract::State;
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use utoipa::ToSchema;

use iwb_domain::readiness::ReadinessCheck;

use crate::market_data::{discover_repo_configs, scan_local_parquet_files, RepoConfigInfo};
use crate::openapi::openapi_document;
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HealthLiveResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub runtime: String,
}

/// Root API health check (`GET /api/`).
pub async fn api_root(State(state): State<AppState>) -> Json<HealthLiveResponse> {
    health_live(State(state)).await
}

/// Liveness probe endpoint.
#[utoipa::path(
    get,
    path = "/api/v1/health/live",
    tag = "system",
    responses(
        (status = 200, description = "Service is live", body = HealthLiveResponse)
    )
)]
pub async fn health_live(State(state): State<AppState>) -> Json<HealthLiveResponse> {
    Json(HealthLiveResponse {
        status: "ok".into(),
        service: "investing-workbench".into(),
        version: state.version().to_string(),
        runtime: "rust".into(),
    })
}

/// System status and SQLite readiness snapshot (compatible with both frontend `SystemStatusPayload` and v2 readiness).
#[utoipa::path(
    get,
    path = "/api/v1/system/status",
    tag = "system",
    responses(
        (status = 200, description = "Current system status snapshot")
    )
)]
pub async fn system_status(State(state): State<AppState>) -> Json<Value> {
    let (db_ok, db_detail, counts) = match state.db().summary_counts() {
        Ok(counts) => {
            let version = state.db().schema_version().unwrap_or(0);
            (
                true,
                format!("SQLite ready (schema v{version})"),
                counts,
            )
        }
        Err(err) => (false, format!("SQLite error: {err}"), Default::default()),
    };

    let configs = discover_repo_configs(state.workspace_root());
    let local_parquets = scan_local_parquet_files(state.workspace_root());
    let dataset_count = if counts.datasets > 0 {
        counts.datasets
    } else {
        local_parquets.len() as u64
    };

    let jobs = state.db().jobs().list(None, 200).unwrap_or_default();
    let (mut j_q, mut j_r, mut j_c, mut j_f, mut j_x) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for j in &jobs {
        match j.status.as_str() {
            "queued" => j_q += 1,
            "running" => j_r += 1,
            "completed" | "succeeded" => j_c += 1,
            "failed" => j_f += 1,
            "cancelled" => j_x += 1,
            _ => {}
        }
    }
    let latest_backtest_job_id = jobs.first().map(|j| j.job_id.clone());

    let (mut pj_q, mut pj_r, mut pj_c, mut pj_f, mut pj_x) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let pairs_job_statuses: Vec<(String, String)> = state
        .db()
        .with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT job_id, status FROM pairs_jobs ORDER BY created_at DESC LIMIT 200",
            )?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .unwrap_or_default();
    for (_, st) in &pairs_job_statuses {
        match st.as_str() {
            "queued" => pj_q += 1,
            "running" => pj_r += 1,
            "completed" | "succeeded" => pj_c += 1,
            "failed" => pj_f += 1,
            "cancelled" => pj_x += 1,
            _ => {}
        }
    }
    let latest_pairs_backtest_job_id = pairs_job_statuses.first().map(|(id, _)| id.clone());

    let latest_run_id = state
        .db()
        .runs()
        .list(1, 0)
        .ok()
        .and_then(|v| v.into_iter().next())
        .map(|r| r.run_id);

    let research_workspaces = state.db().workspaces().list_research().unwrap_or_default();
    let allocation_workspaces = state
        .db()
        .workspaces()
        .list_allocations()
        .unwrap_or_default();
    let latest_research_workspace_id = research_workspaces
        .first()
        .map(|w| w.workspace_id.clone());

    let checks = vec![
        ReadinessCheck {
            name: "sqlite".into(),
            ok: db_ok,
            detail: db_detail,
        },
        ReadinessCheck {
            name: "loopback_policy".into(),
            ok: true,
            detail: if state.allow_non_loopback() {
                "non-loopback explicitly enabled".into()
            } else {
                format!("loopback-first ({})", state.bind_host())
            },
        },
    ];

    let mut warnings: Vec<String> = Vec::new();
    if !db_ok {
        warnings.push("SQLite database check failed".into());
    }

    Json(json!({
        "status": if db_ok { "ok" } else { "degraded" },
        "service": "investing-workbench",
        "version": state.version(),
        "api_version": state.version(),
        "runtime": "rust",
        "started_at": state.started_at().to_rfc3339(),
        "checked_at": Utc::now().to_rfc3339(),
        "runs_count": counts.runs,
        "jobs_count": counts.jobs,
        "datasets_count": dataset_count,
        "config_count": configs.len(),
        "dataset_count": dataset_count,
        "due_dataset_count": 0,
        "artifact_counts": {
            "runs": counts.runs,
            "optimizations": state.list_quant_artifacts_with_prefix("opt:").len(),
            "walkforward": state.list_quant_artifacts_with_prefix("wf:").len(),
            "montecarlo": state.list_quant_artifacts_with_prefix("mc:").len(),
            "pairs_backtests": state.list_quant_artifacts_with_prefix("pairs:").len(),
            "research_workspaces": research_workspaces.len(),
            "allocation_workspaces": allocation_workspaces.len(),
        },
        "job_counts": {
            "queued": j_q,
            "running": j_r,
            "completed": j_c,
            "failed": j_f,
            "cancelled": j_x,
        },
        "job_runtime": {
            "execution_mode": "tokio_native",
            "max_workers": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
            "active_futures": j_r,
        },
        "pairs_job_counts": {
            "queued": pj_q,
            "running": pj_r,
            "completed": pj_c,
            "failed": pj_f,
            "cancelled": pj_x,
        },
        "pairs_job_runtime": {
            "execution_mode": "tokio_native",
            "max_workers": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
            "active_futures": pj_r,
        },
        "latest_run_id": latest_run_id,
        "latest_backtest_job_id": latest_backtest_job_id,
        "latest_pairs_backtest_job_id": latest_pairs_backtest_job_id,
        "latest_pairs_backtest_id": Value::Null,
        "latest_research_workspace_id": latest_research_workspace_id,
        "checks": checks,
        "warnings": warnings,
    }))
}

/// Runtime operational metrics endpoint (`GET /api/v1/system/metrics`).
#[utoipa::path(
    get,
    path = "/api/v1/system/metrics",
    tag = "system",
    responses(
        (status = 200, description = "Server operational metrics")
    )
)]
pub async fn system_metrics(State(state): State<AppState>) -> Json<Value> {
    use std::sync::atomic::Ordering;
    let uptime_seconds = (Utc::now() - state.started_at()).num_seconds().max(0);
    let counts = state.db().summary_counts().unwrap_or_default();
    let m = state.metrics();

    Json(json!({
        "service": "investing-workbench",
        "version": state.version(),
        "runtime": "rust",
        "uptime_seconds": uptime_seconds,
        "http_requests_total": m.requests_total.load(Ordering::Relaxed),
        "http_errors_total": m.errors_total.load(Ordering::Relaxed),
        "comparisons_total": m.comparisons_total.load(Ordering::Relaxed),
        "backtests_total": m.backtests_total.load(Ordering::Relaxed),
        "assistant_turns_total": m.assistant_turns_total.load(Ordering::Relaxed),
        "db_runs_count": counts.runs,
        "db_jobs_count": counts.jobs,
        "db_datasets_count": counts.datasets,
    }))
}

/// Generated OpenAPI 3.1 JSON contract.
#[utoipa::path(
    get,
    path = "/api/v1/openapi.json",
    tag = "system",
    responses(
        (status = 200, description = "OpenAPI JSON specification")
    )
)]
pub async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(openapi_document())
}

/// List available YAML backtest configs under `configs/`.
#[utoipa::path(
    get,
    path = "/api/v1/configs",
    tag = "system",
    responses(
        (status = 200, description = "Repository backtest configurations")
    )
)]
pub async fn list_configs(State(state): State<AppState>) -> Json<Vec<RepoConfigInfo>> {
    Json(discover_repo_configs(state.workspace_root()))
}

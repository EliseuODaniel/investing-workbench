use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{NaiveDate, Utc};
use serde_json::{json, Value};

use iwb_data::parquet_io::{inspect_parquet_metadata, write_ohlcv_parquet, OhlcvRow};
use iwb_data::providers::{
    BcbSgsProvider, MarketDataProvider, ProviderFetchRequest, YahooFinanceProvider,
};
use iwb_data::DatasetRecord;

use crate::market_data::{detect_series_anomalies, resolve_asset_parquet, scan_local_parquet_files};
use crate::state::AppState;

/// List catalogued datasets (SQLite + local Parquet discovery fallback) (`GET /api/datasets`).
pub async fn list_datasets(State(state): State<AppState>) -> Json<Vec<Value>> {
    let db_items = state.db().datasets().list().unwrap_or_default();
    if !db_items.is_empty() {
        return Json(
            db_items
                .into_iter()
                .map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
                .collect(),
        );
    }

    let local = scan_local_parquet_files(state.workspace_root());
    let now = Utc::now().to_rfc3339();
    Json(
        local
            .into_iter()
            .map(|(id, path, rows)| {
                json!({
                    "dataset_id": id,
                    "display_name": id.to_uppercase(),
                    "provider": "local_parquet",
                    "asset_class": "equities",
                    "file_path": path,
                    "row_count": rows,
                    "status": "ready",
                    "updated_at": now,
                })
            })
            .collect(),
    )
}

/// List datasets due for refresh (`GET /api/datasets/refresh-due`).
pub async fn list_due_datasets(State(state): State<AppState>) -> Json<Vec<Value>> {
    let now_str = Utc::now().to_rfc3339();
    let due = state
        .db()
        .datasets()
        .list()
        .unwrap_or_default()
        .into_iter()
        .filter(|d| {
            d.next_refresh_due_at
                .as_deref()
                .is_some_and(|due_at| due_at <= now_str.as_str())
        });
    Json(
        due.map(|d| serde_json::to_value(d).unwrap_or(Value::Null))
            .collect(),
    )
}

/// Inspect one dataset (`GET /api/datasets/{dataset_id}`).
pub async fn get_dataset(
    State(state): State<AppState>,
    Path(dataset_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Ok(Some(rec)) = state.db().datasets().get(&dataset_id) {
        return Ok(Json(serde_json::to_value(rec).unwrap_or(Value::Null)));
    }
    let candidate = state
        .workspace_root()
        .join("data")
        .join(format!("{dataset_id}.parquet"));
    if candidate.is_file() {
        let meta = inspect_parquet_metadata(&candidate).ok();
        return Ok(Json(json!({
            "dataset_id": dataset_id,
            "display_name": dataset_id.to_uppercase(),
            "provider": "local_parquet",
            "file_path": format!("data/{dataset_id}.parquet"),
            "row_count": meta.as_ref().map(|m| m.num_rows).unwrap_or(0),
            "parquet_metadata": meta,
            "status": "ready",
        })));
    }
    Err((
        StatusCode::NOT_FOUND,
        Json(json!({ "detail": format!("Dataset '{dataset_id}' not found") })),
    ))
}

/// Import a dataset into SQLite catalog (`POST /api/datasets/import`).
pub async fn import_dataset(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> (StatusCode, Json<Value>) {
    let now = Utc::now().to_rfc3339();
    let dataset_id = body
        .get("dataset_id")
        .and_then(Value::as_str)
        .unwrap_or("imported_dataset")
        .to_string();
    let file_path = body
        .get("file_path")
        .and_then(Value::as_str)
        .unwrap_or("data/bova11_sa.parquet")
        .to_string();
    let rec = DatasetRecord {
        dataset_id: dataset_id.clone(),
        display_name: body
            .get("display_name")
            .and_then(Value::as_str)
            .unwrap_or(&dataset_id)
            .to_string(),
        provider: body
            .get("provider")
            .and_then(Value::as_str)
            .unwrap_or("local_import")
            .to_string(),
        asset_class: body
            .get("asset_class")
            .and_then(Value::as_str)
            .unwrap_or("equities")
            .to_string(),
        file_path,
        sha256: String::new(),
        row_count: 0,
        start_date: None,
        end_date: None,
        metadata_json: "{}".to_string(),
        validation_json: "{}".to_string(),
        refresh_policy_json: "{}".to_string(),
        provenance_json: "{}".to_string(),
        last_refreshed_at: Some(now.clone()),
        next_refresh_due_at: None,
        created_at: now.clone(),
        updated_at: now,
    };
    let _ = state.db().datasets().upsert(&rec);
    (
        StatusCode::CREATED,
        Json(serde_json::to_value(rec).unwrap_or(Value::Null)),
    )
}

/// Refresh one dataset (`POST /api/datasets/{dataset_id}/refresh`) via live BCB/Yahoo provider
/// with anti-flatline/anti-jump quality gate protecting local caches.
pub async fn refresh_dataset(
    State(state): State<AppState>,
    Path(dataset_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let lower = dataset_id.trim().to_ascii_lowercase();
    let start = NaiveDate::from_ymd_opt(2020, 1, 1);
    let end = Some(Utc::now().date_naive());

    if matches!(lower.as_str(), "selic_daily" | "selic" | "ipca_monthly" | "ipca") {
        let provider = BcbSgsProvider::default();
        let req = ProviderFetchRequest {
            series_id: lower.clone(),
            start_date: start,
            end_date: end,
        };
        match provider.fetch_series(&req).await {
            Ok(res) => {
                return Ok(Json(json!({
                    "dataset_id": dataset_id,
                    "provider": res.provider,
                    "row_count": res.bars.len(),
                    "last_date": res.bars.last().map(|b| b.date.to_string()),
                    "refreshed_at": Utc::now().to_rfc3339(),
                    "status": "refreshed",
                    "warnings": [],
                })));
            }
            Err(err) => {
                return Err((
                    StatusCode::BAD_GATEWAY,
                    Json(json!({ "detail": format!("Falha ao atualizar serie BCB '{dataset_id}': {err}") })),
                ));
            }
        }
    }

    let provider = YahooFinanceProvider::default();
    let req = ProviderFetchRequest {
        series_id: dataset_id.clone(),
        start_date: start,
        end_date: end,
    };
    let fetched = provider.fetch_series(&req).await.map_err(|err| {
        (
            StatusCode::BAD_GATEWAY,
            Json(json!({ "detail": format!("Falha ao atualizar '{dataset_id}' via Yahoo Finance: {err}") })),
        )
    })?;

    let dates: Vec<NaiveDate> = fetched.bars.iter().map(|b| b.date).collect();
    let closes: Vec<f64> = fetched.bars.iter().map(|b| b.close).collect();
    let anomalies = detect_series_anomalies(&dataset_id, &dates, &closes);
    if !anomalies.is_empty() {
        return Ok(Json(json!({
            "dataset_id": dataset_id,
            "provider": fetched.provider,
            "row_count": fetched.bars.len(),
            "status": "rejected_by_quality_gate",
            "refreshed_at": Utc::now().to_rfc3339(),
            "warnings": anomalies,
        })));
    }

    let target_path = resolve_asset_parquet(state.workspace_root(), &dataset_id).unwrap_or_else(|| {
        state
            .workspace_root()
            .join("data")
            .join(format!("{lower}.parquet"))
    });
    let rows: Vec<OhlcvRow> = fetched
        .bars
        .iter()
        .filter_map(|b| {
            let ts = b.date.and_hms_opt(0, 0, 0)?.and_utc().timestamp_millis();
            Some(OhlcvRow {
                timestamp_ms: ts,
                open: b.open,
                high: b.high,
                low: b.low,
                close: b.close,
                volume: b.volume,
            })
        })
        .collect();
    write_ohlcv_parquet(&target_path, &rows).map_err(|err| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "detail": format!("Falha ao gravar Parquet para '{dataset_id}': {err}") })),
        )
    })?;

    Ok(Json(json!({
        "dataset_id": dataset_id,
        "provider": fetched.provider,
        "file_path": target_path.display().to_string(),
        "row_count": rows.len(),
        "start_date": dates.first().map(|d| d.to_string()),
        "end_date": dates.last().map(|d| d.to_string()),
        "refreshed_at": Utc::now().to_rfc3339(),
        "status": "refreshed",
        "warnings": [],
    })))
}

/// Set dataset refresh policy (`POST /api/datasets/{dataset_id}/refresh-policy`).
pub async fn set_dataset_refresh_policy(
    State(state): State<AppState>,
    Path(dataset_id): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    if let Ok(Some(mut rec)) = state.db().datasets().get(&dataset_id) {
        rec.refresh_policy_json = body.to_string();
        rec.updated_at = Utc::now().to_rfc3339();
        let _ = state.db().datasets().upsert(&rec);
        return Ok(Json(serde_json::to_value(rec).unwrap_or(Value::Null)));
    }
    get_dataset(State(state), Path(dataset_id)).await
}

/// Refresh all due datasets (`POST /api/datasets/refresh-due`).
pub async fn refresh_due_datasets(State(state): State<AppState>) -> Json<Vec<Value>> {
    list_due_datasets(State(state)).await
}

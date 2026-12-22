use std::collections::{BTreeMap, HashMap};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::Json;
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use iwb_data::PairsJobRecord;
use iwb_domain::pairs_trading::{
    default_sensitivity_scenarios, run_batch_sensitivity, screen_universe_pairs,
    CointegrationPairsBacktester, OhlcvBar, PairsTradingConfig,
};

use crate::market_data::{load_pairs_ohlcv_bars, load_selic_daily_rates};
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

fn preset_tickers_and_sectors(preset_id: &str) -> Vec<(String, String)> {
    match preset_id.trim().to_ascii_lowercase().as_str() {
        "banks_core" | "b3_banks" => vec![
            ("ITUB4", "banks"),
            ("BBDC4", "banks"),
            ("BBAS3", "banks"),
            ("SANB11", "banks"),
            ("ITSA4", "banks"),
        ],
        "oil_gas_core" => vec![
            ("PETR4", "oil_gas"),
            ("PRIO3", "oil_gas"),
        ],
        "metals_core" => vec![
            ("VALE3", "metals"),
            ("GGBR4", "metals"),
            ("CSNA3", "metals"),
        ],
        "consumer_domestic_core" => vec![
            ("ABEV3", "consumer"),
            ("WEGE3", "industrials"),
            ("SUZB3", "materials"),
        ],
        _ => vec![
            ("ITUB4", "banks"),
            ("BBDC4", "banks"),
            ("BBAS3", "banks"),
            ("SANB11", "banks"),
            ("ITSA4", "banks"),
            ("PETR4", "oil_gas"),
            ("PRIO3", "oil_gas"),
            ("VALE3", "metals"),
            ("GGBR4", "metals"),
            ("CSNA3", "metals"),
            ("WEGE3", "industrials"),
            ("SUZB3", "materials"),
        ],
    }
    .into_iter()
    .map(|(t, s)| (t.to_string(), s.to_string()))
    .collect()
}

fn infer_sector_for_ticker(ticker: &str) -> String {
    let base = ticker
        .trim()
        .to_ascii_uppercase()
        .trim_end_matches(".SA")
        .to_string();
    match base.as_str() {
        "ITUB4" | "BBDC4" | "BBDC3" | "BBAS3" | "SANB11" | "ITSA4" | "BPAC11" => "banks",
        "PETR4" | "PETR3" | "PRIO3" | "RECV3" | "BRAV3" => "oil_gas",
        "VALE3" | "GGBR4" | "CSNA3" | "USIM5" | "CMIN3" => "metals",
        "HGLG11" | "KNRI11" | "XPML11" | "MXRF11" => "fiis",
        _ => "b3_core",
    }
    .to_string()
}

type LoadedPairsUniverse = (
    HashMap<String, Vec<OhlcvBar>>,
    HashMap<String, String>,
    Vec<String>,
);

fn load_universe_from_request(state: &AppState, body: &Value) -> LoadedPairsUniverse {
    let start_date = body
        .get("start_date")
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());
    let end_date = body
        .get("end_date")
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok());

    let requested: Vec<(String, String)> = if let Some(arr) = body.get("tickers").and_then(Value::as_array) {
        arr.iter()
            .filter_map(Value::as_str)
            .map(|t| {
                let norm = t.trim().to_ascii_uppercase().trim_end_matches(".SA").to_string();
                let sec = infer_sector_for_ticker(&norm);
                (norm, sec)
            })
            .collect()
    } else if let (Some(a), Some(b)) = (
        body.get("leg_a").and_then(Value::as_str),
        body.get("leg_b").and_then(Value::as_str),
    ) {
        let na = a.trim().to_ascii_uppercase().trim_end_matches(".SA").to_string();
        let nb = b.trim().to_ascii_uppercase().trim_end_matches(".SA").to_string();
        vec![(na, "pair".to_string()), (nb, "pair".to_string())]
    } else {
        let preset = body
            .get("universe_preset")
            .or_else(|| body.get("preset_id"))
            .and_then(Value::as_str)
            .unwrap_or("banks_core");
        preset_tickers_and_sectors(preset)
    };

    let mut data_by_ticker = HashMap::new();
    let mut sector_map = HashMap::new();
    let mut warnings = Vec::new();
    for (ticker, sector) in requested {
        if let Some(bars) = load_pairs_ohlcv_bars(state.workspace_root(), &ticker, start_date, end_date) {
            data_by_ticker.insert(ticker.clone(), bars);
            sector_map.insert(ticker, sector);
        } else {
            warnings.push(format!(
                "Cache Parquet local indisponivel para ticker {ticker} no periodo solicitado."
            ));
        }
    }
    (data_by_ticker, sector_map, warnings)
}

fn pairs_config_from_request(body: &Value) -> PairsTradingConfig {
    let mut cfg = PairsTradingConfig::default();
    if let Some(v) = body.get("initial_capital").and_then(Value::as_f64) {
        cfg.initial_capital = v.max(1_000.0);
    }
    if let Some(v) = body.get("formation_window").and_then(Value::as_u64) {
        cfg.formation_window = (v as usize).clamp(30, 504);
    }
    if let Some(v) = body.get("test_window").and_then(Value::as_u64) {
        cfg.test_window = (v as usize).clamp(15, 252);
    }
    if let Some(v) = body.get("step_window").and_then(Value::as_u64) {
        cfg.step_window = (v as usize).clamp(15, 252);
    }
    if let Some(v) = body.get("entry_z").or_else(|| body.get("entry_zscore")).and_then(Value::as_f64) {
        cfg.entry_zscore = v.clamp(0.5, 5.0);
    }
    if let Some(v) = body.get("exit_z").or_else(|| body.get("exit_zscore")).and_then(Value::as_f64) {
        cfg.exit_zscore = v.clamp(0.0, 2.5);
    }
    if let Some(v) = body.get("max_coint_pvalue").and_then(Value::as_f64) {
        cfg.max_coint_pvalue = v.clamp(0.01, 0.50);
    }
    if let Some(v) = body.get("max_pairs").and_then(Value::as_u64) {
        cfg.max_pairs = (v as usize).clamp(1, 20);
    }
    cfg
}

/// Screen cointegrated pairs (`POST /api/pairs/screener`) via real `iwb_domain::pairs_trading::screen_universe_pairs`.
pub async fn screen_pairs(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let (data_by_ticker, sector_map, mut warnings) = load_universe_from_request(&state, &body);
    let cfg = pairs_config_from_request(&body);
    let require_cointegration = body
        .get("require_cointegration")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let top_n = body
        .get("top_n")
        .and_then(Value::as_u64)
        .unwrap_or(20)
        .clamp(1, 100) as usize;

    let selic = load_selic_daily_rates(state.workspace_root());
    let bt = CointegrationPairsBacktester::with_options(
        data_by_ticker,
        sector_map,
        cfg.clone(),
        None,
        HashMap::new(),
        if selic.is_empty() { None } else { Some(selic) },
    );

    let common = bt.common_index();
    if common.len() < 30 {
        warnings.push(format!(
            "Calendario comum insuficiente ({} pregoes) para screening de cointegracao.",
            common.len()
        ));
        return Json(json!({
            "screened_at": Utc::now().to_rfc3339(),
            "request": body,
            "common_sessions": common.len(),
            "eligible_assets_count": 0,
            "candidates": [],
            "rejected": [],
            "rejection_summary": {},
            "warnings": warnings,
        }));
    }

    let window_len = cfg.formation_window.min(common.len());
    let formation_dates = &common[common.len() - window_len..];
    let eligible = bt.eligible_universe();
    let adj_map: HashMap<String, BTreeMap<NaiveDate, _>> = bt
        .adjusted_data()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    let screened = screen_universe_pairs(
        &eligible,
        &adj_map,
        formation_dates,
        &cfg,
        require_cointegration,
        top_n,
    );

    Json(json!({
        "screened_at": Utc::now().to_rfc3339(),
        "request": body,
        "formation_start": formation_dates.first().map(|d| d.to_string()),
        "formation_end": formation_dates.last().map(|d| d.to_string()),
        "common_sessions": common.len(),
        "eligible_assets_count": eligible.len(),
        "candidates": screened.candidates,
        "rejected": screened.rejected_pairs,
        "rejection_summary": screened.rejection_summary,
        "warnings": warnings,
    }))
}

/// Run synchronous pairs backtest (`POST /api/pairs/backtests`) via `CointegrationPairsBacktester`.
pub async fn run_pairs_backtest(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("pairs-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let (data_by_ticker, sector_map, mut warnings) = load_universe_from_request(&state, &body);
    let cfg = pairs_config_from_request(&body);
    let require_cointegration = body
        .get("require_cointegration")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let selic = load_selic_daily_rates(state.workspace_root());

    let bt = CointegrationPairsBacktester::with_options(
        data_by_ticker,
        sector_map,
        cfg.clone(),
        None,
        HashMap::new(),
        if selic.is_empty() { None } else { Some(selic) },
    );

    let res = bt.run(require_cointegration);
    let initial_capital = cfg.initial_capital;
    let final_equity = res
        .equity
        .last()
        .map(|p| p.equity)
        .unwrap_or(initial_capital);
    let total_return = if initial_capital > 0.0 {
        (final_equity / initial_capital) - 1.0
    } else {
        0.0
    };
    let mut peak = initial_capital;
    let mut max_dd = 0.0_f64;
    for pt in &res.equity {
        if pt.equity > peak {
            peak = pt.equity;
        }
        if peak > 0.0 {
            let dd = (pt.equity / peak) - 1.0;
            if dd < max_dd {
                max_dd = dd;
            }
        }
    }
    let total_net_pnl: f64 = res.trades.iter().map(|t| t.net_pnl).sum();

    let step = (res.equity.len() / 300).max(1);
    let equity_curve: Vec<Value> = res
        .equity
        .iter()
        .enumerate()
        .filter(|(idx, _)| idx % step == 0 || *idx == res.equity.len() - 1)
        .map(|(_, pt)| {
            json!({
                "date": pt.date.to_string(),
                "equity": (pt.equity * 100.0).round() / 100.0,
                "cash": (pt.cash * 100.0).round() / 100.0,
                "gross_exposure": (pt.gross_exposure * 100.0).round() / 100.0,
            })
        })
        .collect();

    if res.equity.is_empty() {
        warnings.push("Backtest de pares nao gerou curva de patrimonio para a janela solicitada.".to_string());
    }

    let payload = json!({
        "backtest_id": id,
        "status": "completed",
        "created_at": now,
        "request": body,
        "summary": {
            "initial_capital": initial_capital,
            "final_equity": (final_equity * 100.0).round() / 100.0,
            "total_return": total_return,
            "total_return_pct": (total_return * 10000.0).round() / 100.0,
            "max_drawdown": max_dd,
            "max_drawdown_pct": (max_dd * 10000.0).round() / 100.0,
            "closed_trades": res.trades.len(),
            "total_net_pnl": (total_net_pnl * 100.0).round() / 100.0,
            "selected_pairs_count": res.selections.len(),
        },
        "selected_pairs": res.selections,
        "equity_curve": equity_curve,
        "trades": res.trades,
        "warnings": warnings,
    });
    state.store_quant_artifact(format!("pairs:{id}"), payload.clone());
    Json(payload)
}

/// Run batch sensitivity pairs backtest (`POST /api/pairs/backtests/batch`) via Rayon `run_batch_sensitivity`.
pub async fn run_pairs_batch(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = format!("pairs-batch-{}", Uuid::new_v4().simple());
    let (data_by_ticker, sector_map, warnings) = load_universe_from_request(&state, &body);
    let cfg = pairs_config_from_request(&body);
    let scenarios = default_sensitivity_scenarios(&cfg);
    let selic = load_selic_daily_rates(state.workspace_root());
    let selic_ref = if selic.is_empty() { None } else { Some(&selic) };
    let empty_overrides = HashMap::new();

    let batch_results = run_batch_sensitivity(
        &data_by_ticker,
        &sector_map,
        &scenarios,
        None,
        &empty_overrides,
        selic_ref,
    );

    let results_json: Vec<Value> = batch_results
        .into_iter()
        .map(|s| {
            json!({
                "scenario_id": s.scenario_id,
                "label": s.label,
                "require_cointegration": s.require_cointegration,
                "final_equity": (s.final_equity * 100.0).round() / 100.0,
                "total_return": s.total_return,
                "max_drawdown": s.max_drawdown,
                "trade_count": s.trade_count,
                "total_net_pnl": (s.total_net_pnl * 100.0).round() / 100.0,
            })
        })
        .collect();

    let payload = json!({
        "backtest_id": id,
        "status": "completed",
        "created_at": Utc::now().to_rfc3339(),
        "scenario_count": results_json.len(),
        "request": body,
        "results": results_json,
        "warnings": warnings,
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

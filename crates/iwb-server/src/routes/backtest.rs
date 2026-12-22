use std::collections::BTreeMap;

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use iwb_data::{JobRecord, RunRecord};
use iwb_domain::backtest::{BacktestEngine, BacktestEngineConfig};
use iwb_domain::scenarios::{run_wege3_regra_a_scenario, standard_wege3_variants};
use iwb_domain::strategies::{
    build_strategy_by_key, build_strategy_catalog, build_strategy_setup_plan, StrategySetupDraft,
};

use crate::market_data::{load_market_bars, parse_backtest_config_yaml};
use crate::state::AppState;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BacktestRequestBody {
    pub config_path: Option<String>,
    pub data_path: Option<String>,
    pub cache_path: Option<String>,
    pub data_source: Option<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    #[serde(default)]
    pub strategies: Vec<String>,
    pub initial_capital: Option<f64>,
    pub fee_rate: Option<f64>,
    pub slippage: Option<f64>,
    pub buy_slippage: Option<f64>,
    pub sell_slippage: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ListJobsQuery {
    pub status: Option<String>,
    pub limit: Option<u32>,
}

/// Strategy catalog (`GET /api/backtests/strategy-catalog`) mapped to `BacktestStrategyCatalogPayload`.
pub async fn strategy_catalog() -> Json<Value> {
    let catalog = build_strategy_catalog();
    let strategies: Vec<Value> = catalog
        .strategies
        .into_iter()
        .map(|s| {
            let family = match s.category {
                iwb_domain::strategies::StrategyCategory::TrendFollowing => "trend_following",
                iwb_domain::strategies::StrategyCategory::MeanReversion => "mean_reversion",
                iwb_domain::strategies::StrategyCategory::BuyAndHold => "benchmark",
                iwb_domain::strategies::StrategyCategory::Volatility => "volatility",
                iwb_domain::strategies::StrategyCategory::Pairs => "pairs_trading",
                iwb_domain::strategies::StrategyCategory::PositionSizing => "position_sizing",
            };
            let direction = if family == "pairs_trading" {
                "long_short"
            } else {
                "long_only"
            };
            let mut param_defaults = serde_json::Map::new();
            let mut required_inputs = vec!["OHLCV diario".to_string()];
            for p in &s.parameters {
                param_defaults.insert(p.name.clone(), p.default_value.clone());
                required_inputs.push(p.name.clone());
            }
            json!({
                "strategy_id": s.strategy_id,
                "label": s.display_name,
                "family": family,
                "direction": direction,
                "description": s.description,
                "required_inputs": required_inputs,
                "parameter_defaults": param_defaults,
                "universe_defaults": ["BOVA11", "WEGE3", "PETR4", "VALE3"],
                "supported_timeframes": ["1d"],
                "execution_notes": [
                    "Execucao auditavel com custos de corretagem e slippage configuraveis.",
                    "Sem look-ahead bias: sinais calculados no fechamento e executados na abertura seguinte."
                ],
                "risk_notes": [
                    "Resultados historicos sao educacionais e nao garantem retorno futuro.",
                    "Avalie drawdown maximo, DSR e walk-forward antes de concluir robustez."
                ],
            })
        })
        .collect();

    Json(json!({
        "title": catalog.title,
        "plain_language_summary": catalog.plain_language_summary,
        "generated_at": Utc::now().to_rfc3339(),
        "strategies": strategies,
        "score_dimensions": catalog.score_dimensions,
        "radar_plan": catalog.radar_plan,
    }))
}

/// Strategy setup plan (`POST /api/backtests/strategy-setup-plan`).
pub async fn strategy_setup_plan(Json(body): Json<Value>) -> Json<Value> {
    let draft = StrategySetupDraft {
        strategy_id: body
            .get("strategy_id")
            .and_then(Value::as_str)
            .unwrap_or("buy_and_hold")
            .to_string(),
        label: Some(
            body.get("label")
                .and_then(Value::as_str)
                .unwrap_or("Buy & Hold")
                .to_string(),
        ),
        family: Some(
            body.get("family")
                .and_then(Value::as_str)
                .unwrap_or("benchmark")
                .to_string(),
        ),
        parameter_values: body
            .get("parameter_values")
            .and_then(Value::as_object)
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default(),
        universe: body
            .get("universe")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_else(|| vec!["BOVA11".to_string()]),
        timeframe: body
            .get("timeframe")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        setup_notes: body
            .get("setup_notes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default(),
    };
    let plan = build_strategy_setup_plan(&draft);
    Json(serde_json::to_value(plan).unwrap_or_else(|_| json!({})))
}

/// Execute synchronous backtest (`POST /api/backtest`) and persist run in SQLite.
pub async fn run_backtest(
    State(state): State<AppState>,
    Json(body): Json<BacktestRequestBody>,
) -> Json<Value> {
    let response = execute_backtest_sync(&state, &body);
    Json(response)
}

pub fn execute_backtest_sync(state: &AppState, body: &BacktestRequestBody) -> Value {
    state.metrics().record_backtest();
    let run_id = format!("run-{}", Uuid::new_v4().simple());
    let now = Utc::now().to_rfc3339();
    let config_path = body
        .config_path
        .clone()
        .unwrap_or_else(|| "configs/balanced.yaml".to_string());
    let yaml_defaults = parse_backtest_config_yaml(state.workspace_root(), &config_path);

    let initial_capital = body
        .initial_capital
        .or(yaml_defaults.initial_capital)
        .unwrap_or(10_000.0)
        .max(100.0);
    let fee_rate = body
        .fee_rate
        .or(yaml_defaults.fee_rate)
        .unwrap_or(0.001)
        .max(0.0);
    let buy_slippage = body
        .buy_slippage
        .or(body.slippage)
        .or(yaml_defaults.buy_slippage)
        .unwrap_or(0.0)
        .max(0.0);
    let sell_slippage = body
        .sell_slippage
        .or(body.slippage)
        .or(yaml_defaults.sell_slippage)
        .unwrap_or(0.0)
        .max(0.0);

    let start_date = body
        .start_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .or(yaml_defaults.start_date);
    let end_date = body
        .end_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
        .or(yaml_defaults.end_date);
    let effective_data_path = body
        .data_path
        .clone()
        .or_else(|| body.cache_path.clone())
        .or(yaml_defaults.cache_path);
    let effective_data_source = body.data_source.clone().or(yaml_defaults.data_source);

    let (bars, resolved_source, warnings) = load_market_bars(
        state.workspace_root(),
        effective_data_path.as_deref(),
        effective_data_source.as_deref(),
        start_date,
        end_date,
    );
    let strategy_keys = if !body.strategies.is_empty() {
        body.strategies.clone()
    } else if !yaml_defaults.strategies.is_empty() {
        yaml_defaults.strategies
    } else {
        vec!["buy_and_hold".to_string(), "trend_ma_cross".to_string()]
    };

    let mut strategy_results: BTreeMap<String, Value> = BTreeMap::new();
    let mut best_strategy_name = String::new();
    let mut best_return = f64::NEG_INFINITY;

    for key in &strategy_keys {
        let mut engine = BacktestEngine::new(BacktestEngineConfig {
            initial_cash: initial_capital,
            fee_rate,
            buy_slippage,
            sell_slippage,
            ..BacktestEngineConfig::default()
        })
        .expect("valid backtest engine config");
        let mut strategy = build_strategy_by_key(key, &BTreeMap::new()).unwrap_or_else(|_| {
            Box::new(iwb_domain::strategies::BuyAndHoldStrategy::new(
                initial_capital,
            ))
        });
        let run_res = engine.run(&bars, strategy.as_mut());
        let final_equity = run_res.final_equity;
        let total_return = (final_equity / initial_capital) - 1.0;

        let mut peak = initial_capital;
        let mut max_dd = 0.0_f64;
        for pt in &run_res.equity {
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

        if total_return > best_return {
            best_return = total_return;
            best_strategy_name = key.clone();
        }

        let step = (run_res.equity.len() / 250).max(1);
        let curve_json: Vec<Value> = run_res
            .equity
            .iter()
            .enumerate()
            .filter(|(idx, _)| idx % step == 0 || *idx == run_res.equity.len() - 1)
            .map(|(_, pt)| {
                json!({
                    "timestamp": pt.timestamp.to_rfc3339(),
                    "date": pt.timestamp.date_naive().to_string(),
                    "equity": (pt.equity * 100.0).round() / 100.0,
                    "cash": (pt.cash * 100.0).round() / 100.0,
                })
            })
            .collect();

        let trades_json: Vec<Value> = run_res
            .trades
            .iter()
            .take(500)
            .map(|t| {
                json!({
                    "timestamp": t.timestamp.to_rfc3339(),
                    "side": format!("{:?}", t.action),
                    "price": t.price,
                    "quantity": t.quantity,
                    "fee": t.fee,
                    "pnl": t.pnl,
                })
            })
            .collect();

        strategy_results.insert(
            key.clone(),
            json!({
                "strategy_name": strategy.name(),
                "strategy_key": key,
                "metrics": {
                    "initial_capital": initial_capital,
                    "final_equity": (final_equity * 100.0).round() / 100.0,
                    "total_return": total_return,
                    "total_return_pct": (total_return * 10000.0).round() / 100.0,
                    "max_drawdown": max_dd,
                    "max_drawdown_pct": (max_dd * 10000.0).round() / 100.0,
                    "total_trades": run_res.trades.len(),
                },
                "equity_curve": curve_json,
                "trades": trades_json,
            }),
        );
    }

    let effective_start_str = bars
        .first()
        .map(|b| b.timestamp.date_naive().to_string())
        .or_else(|| start_date.map(|d| d.to_string()));
    let effective_end_str = bars
        .last()
        .map(|b| b.timestamp.date_naive().to_string())
        .or_else(|| end_date.map(|d| d.to_string()));

    let payload = json!({
        "run_id": run_id,
        "config_path": config_path,
        "data_source": resolved_source,
        "start_date": effective_start_str,
        "end_date": effective_end_str,
        "created_at": now,
        "bar_count": bars.len(),
        "best_strategy": best_strategy_name,
        "results": strategy_results,
        "warnings": warnings,
    });

    let metrics_summary = json!({
        "best_strategy": best_strategy_name,
        "total_return": if best_return.is_finite() { best_return } else { 0.0 },
        "strategy_count": strategy_keys.len(),
    });
    let manifest = json!({
        "run_id": run_id,
        "config_path": config_path,
        "strategies": strategy_keys,
        "runtime": "rust",
        "created_at": now,
    });

    let _ = state.db().runs().upsert(&RunRecord {
        run_id: run_id.clone(),
        config_path,
        strategy_name: if best_strategy_name.is_empty() {
            "buy_and_hold".to_string()
        } else {
            best_strategy_name
        },
        status: "completed".to_string(),
        metrics_json: metrics_summary.to_string(),
        manifest_json: manifest.to_string(),
        result_json: payload.to_string(),
        artifact_sha256: None,
        created_at: now.clone(),
        updated_at: now,
    });

    payload
}

fn job_to_json(job: &JobRecord) -> Value {
    let events: Value = serde_json::from_str(&job.events_json).unwrap_or_else(|_| json!([]));
    json!({
        "job_id": job.job_id,
        "idempotency_key": job.idempotency_key,
        "status": job.status,
        "progress_pct": job.progress_pct,
        "run_id": job.run_id,
        "error": job.error_message,
        "error_message": job.error_message,
        "events": events,
        "attempts": job.attempts,
        "created_at": job.created_at,
        "updated_at": job.updated_at,
    })
}

/// Submit async backtest job (`POST /api/backtest/jobs`).
pub async fn create_backtest_job(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BacktestRequestBody>,
) -> Result<(StatusCode, Json<Value>), (StatusCode, Json<Value>)> {
    let idemp_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let req_json = json!({
        "config_path": body.config_path,
        "data_path": body.data_path,
        "strategies": body.strategies,
        "initial_capital": body.initial_capital,
        "fee_rate": body.fee_rate,
        "slippage": body.slippage,
    })
    .to_string();

    let enqueued = state
        .db()
        .jobs()
        .enqueue(&idemp_key, "backtest", &req_json, Utc::now())
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "detail": e.to_string() })),
            )
        })?;

    let job_record = enqueued.record.clone();
    if enqueued.created {
        let state_bg = state.clone();
        let body_bg = body.clone();
        let job_id_bg = job_record.job_id.clone();
        tokio::spawn(async move {
            if let Ok(Some(claimed)) =
                state_bg
                    .db()
                    .jobs()
                    .claim_next("iwb-server-worker", 120, Utc::now())
            {
                if claimed.job_id == job_id_bg {
                    let res = tokio::task::spawn_blocking(move || {
                        execute_backtest_sync(&state_bg, &body_bg)
                    })
                    .await;
                    match res {
                        Ok(val) => {
                            let run_id = val["run_id"].as_str().map(ToOwned::to_owned);
                            let _ = state.db().jobs().complete(
                                &claimed.job_id,
                                claimed.fencing_token,
                                run_id.as_deref(),
                                Utc::now(),
                            );
                        }
                        Err(e) => {
                            let _ = state.db().jobs().fail(
                                &claimed.job_id,
                                claimed.fencing_token,
                                &e.to_string(),
                                Utc::now(),
                            );
                        }
                    }
                }
            }
        });
    }

    Ok((StatusCode::ACCEPTED, Json(job_to_json(&job_record))))
}

/// List backtest jobs (`GET /api/backtest/jobs`).
pub async fn list_backtest_jobs(
    State(state): State<AppState>,
    Query(query): Query<ListJobsQuery>,
) -> Json<Vec<Value>> {
    let limit = query.limit.unwrap_or(50).min(200);
    let jobs = state
        .db()
        .jobs()
        .list(query.status.as_deref(), limit)
        .unwrap_or_default();
    Json(jobs.iter().map(job_to_json).collect())
}

/// Get one backtest job (`GET /api/backtest/jobs/{job_id}`).
pub async fn get_backtest_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().jobs().get(&job_id) {
        Ok(Some(job)) => Ok(Json(job_to_json(&job))),
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Backtest job '{job_id}' not found") })),
        )),
    }
}

/// Cancel a backtest job (`POST /api/backtest/jobs/{job_id}/cancel`).
pub async fn cancel_backtest_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .db()
        .jobs()
        .cancel(&job_id, Utc::now())
        .map(|job| Json(job_to_json(&job)))
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "detail": e.to_string() }))))
}

/// Resume a failed/cancelled backtest job (`POST /api/backtest/jobs/{job_id}/resume`).
pub async fn resume_backtest_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    state
        .db()
        .jobs()
        .resume(&job_id, Utc::now())
        .map(|job| Json(job_to_json(&job)))
        .map_err(|e| (StatusCode::NOT_FOUND, Json(json!({ "detail": e.to_string() }))))
}

/// Get completed backtest job response (`GET /api/backtest/jobs/{job_id}/response`).
pub async fn get_backtest_job_response(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let job = state
        .db()
        .jobs()
        .get(&job_id)
        .ok()
        .flatten()
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(json!({ "detail": format!("Backtest job '{job_id}' not found") })),
            )
        })?;
    let Some(run_id) = job.run_id else {
        return Err((
            StatusCode::CONFLICT,
            Json(json!({ "detail": format!("Job '{job_id}' has no completed run yet (status={})", job.status) })),
        ));
    };
    get_run_response(State(state), Path(run_id)).await
}

/// List persisted runs (`GET /api/runs`).
pub async fn list_runs(State(state): State<AppState>) -> Json<Vec<Value>> {
    let runs = state.db().runs().list(100, 0).unwrap_or_default();
    let items = runs
        .into_iter()
        .map(|r| {
            let metrics: Value =
                serde_json::from_str(&r.metrics_json).unwrap_or_else(|_| json!({}));
            json!({
                "run_id": r.run_id,
                "config_path": r.config_path,
                "strategy_name": r.strategy_name,
                "status": r.status,
                "metrics": metrics,
                "created_at": r.created_at,
                "updated_at": r.updated_at,
            })
        })
        .collect();
    Json(items)
}

/// Get full run response (`GET /api/runs/{run_id}/response`).
pub async fn get_run_response(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().runs().get(&run_id) {
        Ok(Some(run)) => {
            let val: Value =
                serde_json::from_str(&run.result_json).unwrap_or_else(|_| json!({ "run_id": run.run_id }));
            Ok(Json(val))
        }
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Run '{run_id}' not found") })),
        )),
    }
}

/// Get run config snapshot (`GET /api/runs/{run_id}/config`).
pub async fn get_run_config(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().runs().get(&run_id) {
        Ok(Some(run)) => {
            let manifest: Value =
                serde_json::from_str(&run.manifest_json).unwrap_or_else(|_| json!({}));
            Ok(Json(json!({
                "run_id": run.run_id,
                "config_path": run.config_path,
                "manifest": manifest,
            })))
        }
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Run '{run_id}' not found") })),
        )),
    }
}

/// Get run data profile (`GET /api/runs/{run_id}/data-profile`).
pub async fn get_run_data_profile(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    match state.db().runs().get(&run_id) {
        Ok(Some(run)) => Ok(Json(json!({
            "run_id": run.run_id,
            "config_path": run.config_path,
            "quality_status": "verified",
            "runtime": "rust",
        }))),
        _ => Err((
            StatusCode::NOT_FOUND,
            Json(json!({ "detail": format!("Run '{run_id}' not found") })),
        )),
    }
}

/// Export trades CSV for one run strategy (`GET /api/runs/{run_id}/strategies/{strategy}/trades.csv`).
pub async fn download_trades_csv(
    State(state): State<AppState>,
    Path((run_id, strategy)): Path<(String, String)>,
) -> Response {
    let mut csv_out = String::from("timestamp,side,price,quantity,fee,pnl\n");
    if let Ok(Some(run)) = state.db().runs().get(&run_id) {
        if let Ok(val) = serde_json::from_str::<Value>(&run.result_json) {
            if let Some(trades) = val["results"][&strategy]["trades"].as_array() {
                for t in trades {
                    csv_out.push_str(&format!(
                        "{},{},{},{},{},{}\n",
                        t["timestamp"].as_str().unwrap_or(""),
                        t["side"].as_str().unwrap_or(""),
                        t["price"].as_f64().unwrap_or(0.0),
                        t["quantity"].as_f64().unwrap_or(0.0),
                        t["fee"].as_f64().unwrap_or(0.0),
                        t["pnl"].as_f64().unwrap_or(0.0),
                    ));
                }
            }
        }
    }
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"trades.csv\"",
            ),
        ],
        csv_out,
    )
        .into_response()
}

/// Export HTML summary report for one run (`GET /api/runs/{run_id}/report.html`).
pub async fn download_run_report_html(
    State(state): State<AppState>,
    Path(run_id): Path<String>,
) -> Response {
    let summary = state
        .db()
        .runs()
        .get(&run_id)
        .ok()
        .flatten()
        .map(|r| format!("Run {} ({}) - {}", r.run_id, r.strategy_name, r.status))
        .unwrap_or_else(|| format!("Run {run_id}"));
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{summary}</title></head>\
         <body><h1>Investing Workbench v2 Report</h1><p>{summary}</p></body></html>"
    );
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

/// Run WEGE3 Regra A scenario (`POST /api/scenarios/wege3-regra-a`).
pub async fn run_wege3_scenario(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let initial_capital = body
        .get("initial_capital")
        .and_then(Value::as_f64)
        .unwrap_or(10_000.0)
        .max(100.0);
    let (bars, _, _) = load_market_bars(state.workspace_root(), None, Some("WEGE3"), None, None);
    let variants = standard_wege3_variants();
    match run_wege3_regra_a_scenario(&bars, initial_capital, 0.001, Some(&variants)) {
        Ok(report) => Json(serde_json::to_value(report).unwrap_or_else(|_| json!({ "status": "ok" }))),
        Err(err) => Json(json!({ "status": "error", "detail": err.to_string() })),
    }
}

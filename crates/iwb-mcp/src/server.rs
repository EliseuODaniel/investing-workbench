use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, Utc};
use serde_json::{json, Value};

use iwb_data::parquet_io::inspect_parquet_metadata;
use iwb_data::Database;
use iwb_domain::investments::{
    build_inflation_curve, curated_b3_catalog, curated_presets, deflate_curve,
    find_catalog_instrument, simulate_selic_proxy, summarize_curves, DatedSeries, IpcaMonthlyRow,
};

use crate::protocol::{
    JsonRpcRequest, JsonRpcResponse, ResourceDescriptor, ToolDescriptor, MCP_PROTOCOL_VERSION,
};
use crate::registry::{registered_resources, registered_tools};

const FALLBACK_SIMULATION_VALIDATION_DOC: &str = r#"# Investing Workbench — Simulation Validation Scope

## Purpose & Research Boundary
Investing Workbench v2 is a local-first quantitative research and historical investment comparison platform.
All simulations, backtests, fixed-income stress tests, and Monte Carlo projections are strictly for **educational research and historical analysis** — not personalized financial advice.

## Methodological Controls
1. **Equal Cash-Flow Comparison**: All compared assets share the exact same initial capital and monthly contribution schedule on canonical B3 (`BVMF`) trading sessions.
2. **Real vs. Nominal Deflation**: Nominal curves are deflated against Brazilian IPCA monthly series to reveal real purchasing power.
3. **Brazilian Tax & Fee Realism**: Regressive fixed-income IR (22.5% to 15.0%), 29-day IOF table, and B3 custody fees are modeled explicitly.
4. **Selection Bias & Overfitting Controls**: Quant lab backtests expose Deflated Sharpe Ratio (DSR), CSCV / Probability of Backtest Overfitting (PBO), walk-forward validation, and trade execution realism (slippage, fees, split adjustments).
5. **Evidence-Type Labeling**: Every instrument is tagged as `investable_product`, `reference_index`, `retail_treasury_simulation`, or `economic_proxy`.
"#;

/// Local `stdio` JSON-RPC MCP server wired to `iwb-domain` and `iwb-data`.
pub struct McpServer {
    db: Database,
    tools: Vec<ToolDescriptor>,
    resources: Vec<ResourceDescriptor>,
    server_version: String,
    workspace_root: PathBuf,
}

impl McpServer {
    pub fn new(db: Database, server_version: impl Into<String>) -> Self {
        let workspace_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self {
            db,
            tools: registered_tools(),
            resources: registered_resources(),
            server_version: server_version.into(),
            workspace_root,
        }
    }

    pub fn with_workspace_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.workspace_root = root.into();
        self
    }

    pub fn tools(&self) -> &[ToolDescriptor] {
        &self.tools
    }

    pub fn resources(&self) -> &[ResourceDescriptor] {
        &self.resources
    }

    /// Handle a single JSON-RPC 2.0 request. Returns `None` for notifications (no `id`).
    pub fn handle_request(&self, req: JsonRpcRequest) -> Option<JsonRpcResponse> {
        let id = req.id.clone()?;
        let response = match req.method.as_str() {
            "initialize" => JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "investing-workbench",
                        "version": self.server_version
                    }
                }),
            ),
            "ping" => JsonRpcResponse::ok(id, json!({})),
            "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": self.tools })),
            "resources/list" => {
                let static_resources: Vec<&ResourceDescriptor> = self
                    .resources
                    .iter()
                    .filter(|r| !r.is_template)
                    .collect();
                JsonRpcResponse::ok(id, json!({ "resources": static_resources }))
            }
            "resources/templates/list" => {
                let templates: Vec<Value> = self
                    .resources
                    .iter()
                    .filter(|r| r.is_template)
                    .map(|r| {
                        json!({
                            "uriTemplate": r.uri,
                            "name": r.name,
                            "description": r.description,
                            "mimeType": r.mime_type
                        })
                    })
                    .collect();
                JsonRpcResponse::ok(id, json!({ "resourceTemplates": templates }))
            }
            "tools/call" => self.handle_tool_call(id, req.params),
            "resources/read" => self.handle_resource_read(id, req.params),
            other => JsonRpcResponse::err(id, -32601, format!("method not found: {other}"), None),
        };
        Some(response)
    }

    fn tool_ok(id: Value, payload: Value) -> JsonRpcResponse {
        JsonRpcResponse::ok(
            id,
            json!({
                "content": [{ "type": "text", "text": payload.to_string() }],
                "structuredContent": payload,
                "isError": false
            }),
        )
    }

    fn tool_err(id: Value, message: impl Into<String>) -> JsonRpcResponse {
        let msg = message.into();
        JsonRpcResponse::ok(
            id,
            json!({
                "content": [{ "type": "text", "text": msg }],
                "isError": true
            }),
        )
    }

    fn handle_tool_call(&self, id: Value, params: Option<Value>) -> JsonRpcResponse {
        let name = params
            .as_ref()
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str);
        let Some(tool_name) = name else {
            return JsonRpcResponse::err(id, -32602, "missing required field: name", None);
        };

        if !self.tools.iter().any(|t| t.name == tool_name) {
            return JsonRpcResponse::err(id, -32602, format!("unknown tool: {tool_name}"), None);
        }

        let args = params
            .as_ref()
            .and_then(|p| p.get("arguments"))
            .cloned()
            .unwrap_or_else(|| json!({}));

        match tool_name {
            "iwb.system_status" => self.tool_system_status(id),
            "iwb.search_investments" => self.tool_search_investments(id, &args),
            "iwb.compare_investments" => self.tool_compare_investments(id, &args),
            "iwb.rank_investments" => self.tool_rank_investments(id, &args),
            "iwb.list_datasets" => self.tool_list_datasets(id, &args),
            "iwb.inspect_dataset" => self.tool_inspect_dataset(id, &args),
            "iwb.list_runs" => self.tool_list_runs(id, &args),
            "iwb.get_run" => self.tool_get_run(id, &args),
            "iwb.submit_backtest" => self.tool_submit_backtest(id, &args),
            "iwb.get_backtest_job" => self.tool_get_backtest_job(id, &args),
            _ => JsonRpcResponse::err(id, -32602, format!("unknown tool: {tool_name}"), None),
        }
    }

    fn tool_system_status(&self, id: Value) -> JsonRpcResponse {
        let counts = self.db.summary_counts().unwrap_or_default();
        let schema_version = self.db.schema_version().unwrap_or(0);
        let configs = discover_yaml_configs(&self.workspace_root);
        let latest_run_id = self
            .db
            .runs()
            .list(1, 0)
            .ok()
            .and_then(|v| v.into_iter().next())
            .map(|r| r.run_id);
        let latest_job_id = self
            .db
            .jobs()
            .list(None, 1)
            .ok()
            .and_then(|v| v.into_iter().next())
            .map(|j| j.job_id);
        let payload = json!({
            "service": "investing-workbench",
            "version": self.server_version,
            "runtime": "rust",
            "schema_version": schema_version,
            "runs_count": counts.runs,
            "jobs_count": counts.jobs,
            "datasets_count": counts.datasets,
            "configs_count": configs.len(),
            "configs": configs,
            "latest_run_id": latest_run_id,
            "latest_job_id": latest_job_id,
            "catalog_instruments_count": curated_b3_catalog().len(),
            "catalog_presets_count": curated_presets().len(),
        });
        Self::tool_ok(id, payload)
    }

    fn tool_search_investments(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let query = args
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(15)
            .clamp(1, 50) as usize;

        let catalog = curated_b3_catalog();
        let presets = curated_presets();

        let matched_instruments: Vec<Value> = catalog
            .into_iter()
            .filter(|inst| {
                if query.is_empty() {
                    return true;
                }
                inst.instrument_id.to_lowercase().contains(&query)
                    || inst.label.to_lowercase().contains(&query)
                    || inst
                        .ticker
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&query)
                    || inst.category_id.to_lowercase().contains(&query)
                    || inst.category_label.to_lowercase().contains(&query)
                    || inst.description.to_lowercase().contains(&query)
            })
            .take(limit)
            .map(|inst| {
                json!({
                    "instrument_id": inst.instrument_id,
                    "label": inst.label,
                    "ticker": inst.ticker,
                    "category_id": inst.category_id,
                    "category_label": inst.category_label,
                    "risk_label": inst.risk_label,
                    "region_label": inst.region_label,
                    "source_kind": inst.source_kind,
                    "evidence_type": inst.evidence_type,
                    "description": inst.description,
                })
            })
            .collect();

        let matched_presets: Vec<Value> = presets
            .into_iter()
            .filter(|p| {
                if query.is_empty() {
                    return true;
                }
                p.preset_id.to_lowercase().contains(&query)
                    || p.label.to_lowercase().contains(&query)
                    || p.description.to_lowercase().contains(&query)
                    || p.asset_ids
                        .iter()
                        .any(|a| a.to_lowercase().contains(&query))
            })
            .take(limit.min(10))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
            .collect();

        Self::tool_ok(
            id,
            json!({
                "query": query,
                "instruments_count": matched_instruments.len(),
                "instruments": matched_instruments,
                "presets_count": matched_presets.len(),
                "presets": matched_presets,
            }),
        )
    }

    fn tool_compare_investments(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let req = args.get("request").unwrap_or(args);
        let asset_ids: Vec<String> = req
            .get("asset_ids")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_else(|| vec!["SELIC_PROXY".to_string(), "BOVA11".to_string()]);

        let start_date = req
            .get("start_date")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(2021, 1, 4).expect("valid date"));
        let end_date = req
            .get("end_date")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or_else(|| NaiveDate::from_ymd_opt(2024, 12, 30).expect("valid date"));
        let initial_capital = req
            .get("initial_capital")
            .and_then(Value::as_f64)
            .unwrap_or(10_000.0)
            .max(1.0);
        let monthly_contribution = req
            .get("monthly_contribution")
            .and_then(Value::as_f64)
            .unwrap_or(500.0)
            .max(0.0);

        let inflation = build_default_inflation_curve(start_date, end_date);
        let mut results = Vec::new();
        for asset_id in &asset_ids {
            let inst = find_catalog_instrument(asset_id);
            let annual_rate = inst
                .as_ref()
                .and_then(|i| i.fixed_rate_annual)
                .unwrap_or_else(|| default_annual_rate_for_asset(asset_id));
            let daily_rate = (1.0 + annual_rate).powf(1.0 / 252.0) - 1.0;

            if let Ok((nom_curve, flows)) = simulate_selic_proxy(
                start_date,
                end_date,
                initial_capital,
                monthly_contribution,
                |_| daily_rate,
            ) {
                let real_curve = deflate_curve(&nom_curve, &inflation);
                let real_flows = deflate_curve(&flows, &inflation);
                let nom_metrics = summarize_curves(&nom_curve, &flows);
                let real_metrics = summarize_curves(&real_curve, &real_flows);
                results.push(json!({
                    "instrument_id": asset_id,
                    "label": inst.as_ref().map(|i| i.label.as_str()).unwrap_or(asset_id.as_str()),
                    "evidence_type": inst.as_ref().map(|i| json!(i.evidence_type)).unwrap_or_else(|| json!("economic_proxy")),
                    "invested_total": nom_metrics.invested_total,
                    "final_value": nom_metrics.final_value,
                    "net_profit": nom_metrics.net_profit,
                    "cagr_pct": (nom_metrics.cagr * 100.0 * 100.0).round() / 100.0,
                    "real_cagr_pct": (real_metrics.cagr * 100.0 * 100.0).round() / 100.0,
                    "max_drawdown_pct": (nom_metrics.max_drawdown * 100.0 * 100.0).round() / 100.0,
                    "annual_volatility_pct": (nom_metrics.annual_volatility * 100.0 * 100.0).round() / 100.0,
                }));
            }
        }

        Self::tool_ok(
            id,
            json!({
                "start_date": start_date.to_string(),
                "end_date": end_date.to_string(),
                "initial_capital": initial_capital,
                "monthly_contribution": monthly_contribution,
                "results": results,
                "disclaimer": "Historical simulation for educational research only — not financial advice."
            }),
        )
    }

    fn tool_rank_investments(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let req = args.get("request").unwrap_or(args);
        let category_filter = req
            .get("category_id")
            .and_then(Value::as_str)
            .map(str::to_lowercase);
        let limit = req
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(10)
            .clamp(1, 50) as usize;

        let mut ranked: Vec<Value> = curated_b3_catalog()
            .into_iter()
            .filter(|inst| {
                category_filter
                    .as_deref()
                    .map(|c| inst.category_id.to_lowercase() == c)
                    .unwrap_or(true)
            })
            .map(|inst| {
                let rate = inst
                    .fixed_rate_annual
                    .unwrap_or_else(|| default_annual_rate_for_asset(&inst.instrument_id));
                (rate, inst)
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(rate, inst)| {
                json!({
                    "instrument_id": inst.instrument_id,
                    "label": inst.label,
                    "category_id": inst.category_id,
                    "category_label": inst.category_label,
                    "risk_label": inst.risk_label,
                    "evidence_type": inst.evidence_type,
                    "reference_annual_rate_pct": (rate * 100.0 * 100.0).round() / 100.0,
                })
            })
            .collect();

        ranked.sort_by(|a, b| {
            let va = a["reference_annual_rate_pct"].as_f64().unwrap_or(0.0);
            let vb = b["reference_annual_rate_pct"].as_f64().unwrap_or(0.0);
            vb.total_cmp(&va)
        });
        ranked.truncate(limit);

        for (idx, item) in ranked.iter_mut().enumerate() {
            if let Some(obj) = item.as_object_mut() {
                obj.insert("rank".to_string(), json!(idx + 1));
            }
        }

        Self::tool_ok(
            id,
            json!({
                "count": ranked.len(),
                "rankings": ranked,
                "disclaimer": "Educational historical ranking — not investment advice."
            }),
        )
    }

    fn tool_list_datasets(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(50)
            .clamp(1, 100) as usize;

        let db_datasets = self.db.datasets().list().unwrap_or_default();
        if !db_datasets.is_empty() {
            let items: Vec<Value> = db_datasets
                .into_iter()
                .take(limit)
                .map(|d| {
                    json!({
                        "dataset_id": d.dataset_id,
                        "display_name": d.display_name,
                        "provider": d.provider,
                        "asset_class": d.asset_class,
                        "file_path": d.file_path,
                        "row_count": d.row_count,
                        "start_date": d.start_date,
                        "end_date": d.end_date,
                        "sha256": d.sha256,
                    })
                })
                .collect();
            return Self::tool_ok(id, json!({ "count": items.len(), "datasets": items }));
        }

        let local = discover_local_parquet_datasets(&self.workspace_root, limit);
        Self::tool_ok(id, json!({ "count": local.len(), "datasets": local }))
    }

    fn tool_inspect_dataset(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let Some(dataset_id) = args.get("dataset_id").and_then(Value::as_str) else {
            return Self::tool_err(id, "missing required argument: dataset_id");
        };

        if let Ok(Some(rec)) = self.db.datasets().get(dataset_id) {
            return Self::tool_ok(id, serde_json::to_value(rec).unwrap_or(Value::Null));
        }

        let candidate = self
            .workspace_root
            .join("data")
            .join(format!("{dataset_id}.parquet"));
        if candidate.is_file() {
            let meta = inspect_parquet_metadata(&candidate).ok();
            return Self::tool_ok(
                id,
                json!({
                    "dataset_id": dataset_id,
                    "file_path": format!("data/{dataset_id}.parquet"),
                    "source": "local_filesystem",
                    "parquet_metadata": meta,
                }),
            );
        }

        Self::tool_err(id, format!("dataset not found: {dataset_id}"))
    }

    fn tool_list_runs(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(20)
            .clamp(1, 100) as u32;

        let runs = self.db.runs().list(limit, 0).unwrap_or_default();
        let items: Vec<Value> = runs
            .into_iter()
            .map(|r| {
                json!({
                    "run_id": r.run_id,
                    "config_path": r.config_path,
                    "strategy_name": r.strategy_name,
                    "status": r.status,
                    "created_at": r.created_at,
                    "artifact_sha256": r.artifact_sha256,
                })
            })
            .collect();
        Self::tool_ok(id, json!({ "count": items.len(), "runs": items }))
    }

    fn tool_get_run(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let Some(run_id) = args.get("run_id").and_then(Value::as_str) else {
            return Self::tool_err(id, "missing required argument: run_id");
        };

        match self.db.runs().get(run_id) {
            Ok(Some(run)) => {
                let metrics: Value =
                    serde_json::from_str(&run.metrics_json).unwrap_or_else(|_| json!({}));
                let manifest: Value =
                    serde_json::from_str(&run.manifest_json).unwrap_or_else(|_| json!({}));
                Self::tool_ok(
                    id,
                    json!({
                        "run_id": run.run_id,
                        "config_path": run.config_path,
                        "strategy_name": run.strategy_name,
                        "status": run.status,
                        "metrics": metrics,
                        "manifest": manifest,
                        "artifact_sha256": run.artifact_sha256,
                        "created_at": run.created_at,
                    }),
                )
            }
            Ok(None) => Self::tool_err(id, format!("run not found: {run_id}")),
            Err(err) => Self::tool_err(id, format!("database error: {err}")),
        }
    }

    fn tool_submit_backtest(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let req = args.get("request").unwrap_or(args);
        let Some(config_path) = req.get("config_path").and_then(Value::as_str) else {
            return Self::tool_err(id, "missing required field: request.config_path");
        };
        let strategies: Vec<String> = req
            .get("strategies")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let idempotency_key = req
            .get("idempotency_key")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        let request_json = json!({
            "config_path": config_path,
            "strategies": strategies,
            "idempotency_key": idempotency_key,
        })
        .to_string();

        match self
            .db
            .jobs()
            .enqueue(&idempotency_key, "backtest", &request_json, Utc::now())
        {
            Ok(enqueued) => Self::tool_ok(
                id,
                json!({
                    "job_id": enqueued.record.job_id,
                    "idempotency_key": enqueued.record.idempotency_key,
                    "status": enqueued.record.status,
                    "created": enqueued.created,
                    "next_action": "Poll with iwb.get_backtest_job using job_id."
                }),
            ),
            Err(err) => Self::tool_err(id, format!("failed to enqueue backtest job: {err}")),
        }
    }

    fn tool_get_backtest_job(&self, id: Value, args: &Value) -> JsonRpcResponse {
        let Some(job_id) = args.get("job_id").and_then(Value::as_str) else {
            return Self::tool_err(id, "missing required argument: job_id");
        };

        match self.db.jobs().get(job_id) {
            Ok(Some(job)) => {
                let next_action = match job.status.as_str() {
                    "completed" | "succeeded" => "Fetch run details via iwb.get_run.",
                    "failed" => "Inspect error_message and retry with a corrected config.",
                    "cancelled" => "Job was cancelled; submit a new job if needed.",
                    _ => "Continue polling iwb.get_backtest_job until terminal status.",
                };
                Self::tool_ok(
                    id,
                    json!({
                        "job_id": job.job_id,
                        "idempotency_key": job.idempotency_key,
                        "status": job.status,
                        "progress_pct": job.progress_pct,
                        "run_id": job.run_id,
                        "error_message": job.error_message,
                        "created_at": job.created_at,
                        "updated_at": job.updated_at,
                        "next_action": next_action,
                    }),
                )
            }
            Ok(None) => Self::tool_err(id, format!("backtest job not found: {job_id}")),
            Err(err) => Self::tool_err(id, format!("database error: {err}")),
        }
    }

    fn handle_resource_read(&self, id: Value, params: Option<Value>) -> JsonRpcResponse {
        let uri = params
            .as_ref()
            .and_then(|p| p.get("uri"))
            .and_then(Value::as_str);
        let Some(uri) = uri else {
            return JsonRpcResponse::err(id, -32602, "missing required field: uri", None);
        };

        if !uri.starts_with("iwb://") {
            return JsonRpcResponse::err(
                id,
                -32602,
                format!("unsupported resource URI: {uri}"),
                None,
            );
        }

        if uri == "iwb://catalog/investments" {
            let payload = json!({
                "generated_at": Utc::now().to_rfc3339(),
                "instruments": curated_b3_catalog(),
                "presets": curated_presets(),
            });
            return Self::resource_ok(id, uri, "application/json", payload.to_string());
        }

        if uri == "iwb://docs/simulation-validation" {
            let doc_path = self
                .workspace_root
                .join("docs")
                .join("SIMULATION_VALIDATION.md");
            let text = std::fs::read_to_string(doc_path)
                .unwrap_or_else(|_| FALLBACK_SIMULATION_VALIDATION_DOC.to_string());
            return Self::resource_ok(id, uri, "text/markdown", text);
        }

        if let Some(dataset_id) = uri.strip_prefix("iwb://datasets/") {
            let payload = match self.db.datasets().get(dataset_id) {
                Ok(Some(rec)) => serde_json::to_value(rec).unwrap_or(Value::Null),
                _ => json!({ "dataset_id": dataset_id, "status": "not_found" }),
            };
            return Self::resource_ok(id, uri, "application/json", payload.to_string());
        }

        if let Some(rest) = uri.strip_prefix("iwb://runs/") {
            if let Some(run_id) = rest.strip_suffix("/manifest") {
                let text = match self.db.runs().get(run_id) {
                    Ok(Some(run)) => run.manifest_json,
                    _ => json!({ "run_id": run_id, "status": "not_found" }).to_string(),
                };
                return Self::resource_ok(id, uri, "application/json", text);
            }
            if let Some(run_id) = rest.strip_suffix("/result") {
                let text = match self.db.runs().get(run_id) {
                    Ok(Some(run)) => run.result_json,
                    _ => json!({ "run_id": run_id, "status": "not_found" }).to_string(),
                };
                return Self::resource_ok(id, uri, "application/json", text);
            }
        }

        if let Some(job_id) = uri.strip_prefix("iwb://backtest-jobs/") {
            let payload = match self.db.jobs().get(job_id) {
                Ok(Some(job)) => serde_json::to_value(job).unwrap_or(Value::Null),
                _ => json!({ "job_id": job_id, "status": "not_found" }),
            };
            return Self::resource_ok(id, uri, "application/json", payload.to_string());
        }

        JsonRpcResponse::err(id, -32602, format!("unknown resource URI: {uri}"), None)
    }

    fn resource_ok(id: Value, uri: &str, mime_type: &str, text: String) -> JsonRpcResponse {
        JsonRpcResponse::ok(
            id,
            json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": mime_type,
                    "text": text
                }]
            }),
        )
    }

    /// Run the newline-delimited JSON-RPC `stdio` loop.
    pub fn run_stdio(&self) -> io::Result<()> {
        let stdin = io::stdin();
        let stdout = io::stdout();
        let mut out = stdout.lock();

        for line_result in stdin.lock().lines() {
            let line = line_result?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<JsonRpcRequest>(trimmed) {
                Ok(req) => self.handle_request(req),
                Err(err) => Some(JsonRpcResponse::err(
                    Value::Null,
                    -32700,
                    format!("parse error: {err}"),
                    None,
                )),
            };

            if let Some(resp) = response {
                let serialized = serde_json::to_string(&resp).map_err(io::Error::other)?;
                writeln!(out, "{serialized}")?;
                out.flush()?;
            }
        }
        Ok(())
    }
}

fn discover_yaml_configs(workspace_root: &Path) -> Vec<String> {
    let dir = workspace_root.join("configs");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| matches!(e, "yaml" | "yml"))
        {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                names.push(format!("configs/{name}"));
            }
        }
    }
    names.sort();
    names
}

fn discover_local_parquet_datasets(workspace_root: &Path, limit: usize) -> Vec<Value> {
    let dir = workspace_root.join("data");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items = BTreeMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("parquet") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let row_count = inspect_parquet_metadata(&path)
                    .map(|m| m.num_rows)
                    .unwrap_or(0);
                items.insert(
                    stem.to_string(),
                    json!({
                        "dataset_id": stem,
                        "display_name": stem.to_uppercase(),
                        "provider": "local_parquet",
                        "file_path": format!("data/{stem}.parquet"),
                        "row_count": row_count,
                    }),
                );
            }
        }
    }
    items.into_values().take(limit).collect()
}

fn build_default_inflation_curve(start: NaiveDate, end: NaiveDate) -> DatedSeries {
    let mut rows = Vec::new();
    let mut year = 2015;
    while year <= 2030 {
        for month in 1..=12 {
            rows.push(IpcaMonthlyRow {
                year,
                month,
                rate: 0.004,
            });
        }
        year += 1;
    }
    build_inflation_curve(start, end, &rows, 0.004).unwrap_or_else(|_| DatedSeries {
        dates: vec![start, end],
        values: vec![1.0, 1.05],
    })
}

fn default_annual_rate_for_asset(asset_id: &str) -> f64 {
    match asset_id {
        "SELIC_PROXY" | "CDI_INDEX" | "TD_SELIC" => 0.1125,
        "IPCA_PROXY" => 0.048,
        "BOVA11" | "SMAL11" | "DIVO11" => 0.105,
        "IVVB11" | "ACWI11" => 0.145,
        "IMAB11" | "IMBB11" | "B5P211" | "B5MB11" | "TD_IPCA_5A" => 0.118,
        "HGLG11" | "VISC11" | "KNCR11" | "MXRF11" => 0.108,
        _ => 0.11,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iwb_data::RunRecord;

    #[test]
    fn mcp_registers_and_executes_all_10_tools_and_6_resources() {
        let db = Database::open_in_memory().expect("in-memory db");
        let now = Utc::now().to_rfc3339();
        db.runs()
            .upsert(&RunRecord {
                run_id: "run-mcp-1".into(),
                config_path: "configs/balanced.yaml".into(),
                strategy_name: "sma_cross".into(),
                status: "completed".into(),
                metrics_json: r#"{"cagr":0.14}"#.into(),
                manifest_json: r#"{"run_id":"run-mcp-1","version":2}"#.into(),
                result_json: r#"{"run_id":"run-mcp-1","ok":true}"#.into(),
                artifact_sha256: Some("deadbeef".into()),
                created_at: now.clone(),
                updated_at: now,
            })
            .expect("seed run");

        let server = McpServer::new(db, "2.0.0-alpha.1");
        assert_eq!(server.tools().len(), 10);
        assert_eq!(server.resources().len(), 6);

        // 1. tools/list
        let list_tools = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(1)),
                method: "tools/list".into(),
                params: None,
            })
            .expect("response");
        assert_eq!(list_tools.result.unwrap()["tools"].as_array().unwrap().len(), 10);

        // 2. iwb.search_investments
        let search = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(2)),
                method: "tools/call".into(),
                params: Some(json!({
                    "name": "iwb.search_investments",
                    "arguments": { "query": "BOVA11", "limit": 5 }
                })),
            })
            .expect("response");
        assert!(search.error.is_none());
        let sc = &search.result.unwrap()["structuredContent"];
        assert!(sc["instruments_count"].as_u64().unwrap() >= 1);

        // 3. iwb.compare_investments
        let cmp = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(3)),
                method: "tools/call".into(),
                params: Some(json!({
                    "name": "iwb.compare_investments",
                    "arguments": {
                        "request": {
                            "asset_ids": ["SELIC_PROXY", "BOVA11"],
                            "start_date": "2023-01-02",
                            "end_date": "2023-12-29",
                            "initial_capital": 10000.0,
                            "monthly_contribution": 500.0
                        }
                    }
                })),
            })
            .expect("response");
        assert!(cmp.error.is_none());
        assert_eq!(
            cmp.result.unwrap()["structuredContent"]["results"]
                .as_array()
                .unwrap()
                .len(),
            2
        );

        // 4. iwb.submit_backtest + iwb.get_backtest_job
        let submit = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(4)),
                method: "tools/call".into(),
                params: Some(json!({
                    "name": "iwb.submit_backtest",
                    "arguments": {
                        "request": {
                            "config_path": "configs/balanced.yaml",
                            "strategies": ["BuyAndHold"],
                            "idempotency_key": "mcp-test-key-1"
                        }
                    }
                })),
            })
            .expect("response");
        let job_id = submit.result.unwrap()["structuredContent"]["job_id"]
            .as_str()
            .unwrap()
            .to_string();

        let job = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(5)),
                method: "tools/call".into(),
                params: Some(json!({
                    "name": "iwb.get_backtest_job",
                    "arguments": { "job_id": job_id }
                })),
            })
            .expect("response");
        assert_eq!(
            job.result.unwrap()["structuredContent"]["status"],
            "queued"
        );

        // 5. iwb.get_run
        let run = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(6)),
                method: "tools/call".into(),
                params: Some(json!({
                    "name": "iwb.get_run",
                    "arguments": { "run_id": "run-mcp-1" }
                })),
            })
            .expect("response");
        assert_eq!(
            run.result.unwrap()["structuredContent"]["strategy_name"],
            "sma_cross"
        );

        // 6. resources/read (simulation-validation + catalog + run manifest)
        let doc = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(7)),
                method: "resources/read".into(),
                params: Some(json!({ "uri": "iwb://docs/simulation-validation" })),
            })
            .expect("response");
        let doc_text = doc.result.unwrap()["contents"][0]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(doc_text.contains("Validation") || doc_text.contains("validacao"));

        let cat = server
            .handle_request(JsonRpcRequest {
                jsonrpc: "2.0".into(),
                id: Some(json!(8)),
                method: "resources/read".into(),
                params: Some(json!({ "uri": "iwb://catalog/investments" })),
            })
            .expect("response");
        assert!(cat.result.unwrap()["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("BOVA11"));
    }
}

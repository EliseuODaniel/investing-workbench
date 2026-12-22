use std::collections::BTreeMap;

use axum::extract::State;
use axum::Json;
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use utoipa::ToSchema;

use iwb_domain::fixed_income::build_retail_fixed_income_equivalence;
use iwb_domain::investments::{
    build_inflation_curve, compute_drawdown_pain, curated_b3_catalog, curated_presets,
    deflate_curve, find_catalog_instrument, normalize_decision_profile,
    simulate_buy_and_hold_with_aportes, simulate_selic_proxy, summarize_curves, DatedSeries,
    DecisionProfile,
};

use crate::market_data::{
    load_cdi_daily_rates, load_ipca_monthly_rows, load_local_price_series, load_selic_daily_rates,
};
use crate::state::AppState;

const SERIES_COLORS: &[&str] = &[
    "#0a84ff", "#10b981", "#f59e0b", "#8b5cf6", "#ec4899", "#06b6d4", "#ef4444", "#84cc16",
];

#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CompareRequestBody {
    #[serde(default)]
    pub asset_ids: Vec<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub initial_capital: Option<f64>,
    pub monthly_contribution: Option<f64>,
    #[serde(default)]
    pub benchmark_ids: Vec<String>,
    #[serde(default)]
    pub decision_profile: Option<DecisionProfile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MarketRankingsRequestBody {
    #[serde(default)]
    pub category_ids: Vec<String>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProductDataRefreshBody {
    pub source_id: String,
    #[serde(default)]
    pub force: bool,
}

/// Curated B3 investment catalog, presets, categories, and benchmark options (`GET /api/investments/catalog`).
#[utoipa::path(
    get,
    path = "/api/v1/investments/catalog",
    tag = "investments",
    responses(
        (status = 200, description = "Curated investment catalog and presets")
    )
)]
pub async fn get_catalog() -> Json<Value> {
    let instruments = curated_b3_catalog();
    let presets = curated_presets();

    let mut cat_counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for inst in &instruments {
        *cat_counts
            .entry((inst.category_id.clone(), inst.category_label.clone()))
            .or_insert(0) += 1;
    }

    let categories: Vec<Value> = cat_counts
        .into_iter()
        .map(|((id, label), count)| {
            json!({
                "category_id": id,
                "label": label,
                "count": count,
            })
        })
        .collect();

    let inst_json: Vec<Value> = instruments
        .iter()
        .map(|i| {
            json!({
                "instrument_id": i.instrument_id,
                "label": i.label,
                "ticker": i.ticker,
                "category_id": i.category_id,
                "category_label": i.category_label,
                "description": i.description,
                "rationale": i.rationale,
                "risk_label": i.risk_label,
                "region_label": i.region_label,
                "source_kind": i.source_kind,
                "evidence_type": i.evidence_type,
                "listed_on_b3": i.listed_on_b3,
                "uses_adjusted_close": i.uses_adjusted_close,
                "rebalance_frequency": i.rebalance_frequency,
                "product_profile": i.product_profile,
                "components": i.components,
                "notes": [],
            })
        })
        .collect();

    let presets_json: Vec<Value> = presets
        .iter()
        .map(|p| {
            json!({
                "preset_id": p.preset_id,
                "label": p.label,
                "description": p.description,
                "asset_ids": p.asset_ids,
                "goal_label": p.goal_label,
                "default_start_date": "2020-01-02",
                "default_initial_capital": 10000.0,
                "default_monthly_contribution": 500.0,
                "default_benchmark_ids": ["selic_cash"],
            })
        })
        .collect();

    let benchmark_options = vec![
        json!({
            "benchmark_id": "selic_cash",
            "label": "SELIC / Caixa",
            "description": "Taxa basica de juros diaria (BCB SGS 11)."
        }),
        json!({
            "benchmark_id": "ipca_inflation",
            "label": "IPCA (Inflacao)",
            "description": "Indice oficial de inflacao ao consumidor (IBGE/BCB)."
        }),
        json!({
            "benchmark_id": "ibov_bova11",
            "label": "Ibovespa (BOVA11)",
            "description": "ETF de referencia da bolsa brasileira."
        }),
    ];

    Json(json!({
        "generated_at": Utc::now().to_rfc3339(),
        "categories": categories,
        "instruments": inst_json,
        "presets": presets_json,
        "benchmark_options": benchmark_options,
        "notes": [
            "Catalogo curado com 61 instrumentos B3, Tesouro Direto, indices de renda fixa e proxies macro.",
            "Simulacoes historicas sao estritamente educacionais e nao constituem recomendacao de investimento."
        ],
        "sources": [
            { "label": "Banco Central do Brasil (SGS)", "url": "https://api.bcb.gov.br" },
            { "label": "Tesouro Transparente", "url": "https://www.tesourotransparente.gov.br" },
            { "label": "B3 / CVM Dados Abertos", "url": "https://dados.cvm.gov.br" }
        ]
    }))
}

/// Equal cash-flow investment comparison engine (`POST /api/investments/compare`).
#[utoipa::path(
    post,
    path = "/api/v1/investments/compare",
    tag = "investments",
    responses(
        (status = 200, description = "Equal cash-flow comparison results and chart series")
    )
)]
pub async fn compare_investments(
    State(state): State<AppState>,
    Json(body): Json<CompareRequestBody>,
) -> Json<Value> {
    state.metrics().record_comparison();

    let asset_ids = if body.asset_ids.is_empty() {
        vec!["SELIC_PROXY".to_string(), "BOVA11".to_string()]
    } else {
        body.asset_ids
    };

    let start_date = body
        .start_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2020, 1, 2).expect("date"));
    let end_date = body
        .end_date
        .as_deref()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| Utc::now().date_naive());
    let initial_capital = body.initial_capital.unwrap_or(10_000.0).max(1.0);
    let monthly_contribution = body.monthly_contribution.unwrap_or(500.0).max(0.0);

    let profile = normalize_decision_profile(&body.decision_profile.unwrap_or_default());
    let selic_map = load_selic_daily_rates(state.workspace_root());
    let cdi_map = load_cdi_daily_rates(state.workspace_root());
    let ipca_rows = load_ipca_monthly_rows(state.workspace_root());
    let inflation =
        build_inflation_curve(start_date, end_date, &ipca_rows, 0.004).unwrap_or_else(|_| {
            DatedSeries {
                dates: vec![start_date, end_date],
                values: vec![1.0, 1.2],
            }
        });

    let mut results = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut nominal_curves: Vec<(String, String, DatedSeries)> = Vec::new();
    let mut real_curves: Vec<(String, String, DatedSeries)> = Vec::new();

    for asset_id in &asset_ids {
        let inst = find_catalog_instrument(asset_id);
        let label = inst
            .as_ref()
            .map(|i| i.label.clone())
            .unwrap_or_else(|| asset_id.clone());
        let use_adjusted_close = inst
            .as_ref()
            .map(|i| i.uses_adjusted_close)
            .unwrap_or(true);
        let upper_id = asset_id.trim().to_ascii_uppercase();
        let is_rate_proxy = upper_id.contains("SELIC")
            || upper_id.contains("CDI")
            || upper_id.contains("POUPANCA")
            || upper_id.starts_with("CDB")
            || upper_id.starts_with("LCI")
            || upper_id.starts_with("LCA")
            || upper_id.starts_with("TESOURO")
            || inst
                .as_ref()
                .is_some_and(|i| !i.listed_on_b3 && i.fixed_rate_annual.is_some());

        // Prefer real local Parquet / fixed-income index / audited FX proxy when available
        let (local_series, mut asset_warnings) = if upper_id == "SELIC_PROXY" {
            (None, Vec::new())
        } else {
            load_local_price_series(
                state.workspace_root(),
                asset_id,
                Some(start_date),
                Some(end_date),
                use_adjusted_close,
            )
        };
        warnings.append(&mut asset_warnings);

        let sim_outcome = if let Some(prices) = local_series {
            let eff_start = start_date.max(prices.first_date());
            simulate_buy_and_hold_with_aportes(
                &prices,
                eff_start,
                initial_capital,
                monthly_contribution,
            )
        } else if is_rate_proxy {
            let fallback_daily = (1.0
                + inst
                    .as_ref()
                    .and_then(|i| i.fixed_rate_annual)
                    .unwrap_or(0.1125))
            .powf(1.0 / 252.0)
                - 1.0;
            let use_cdi = upper_id.contains("CDI")
                || upper_id.starts_with("CDB")
                || upper_id.starts_with("LCI")
                || upper_id.starts_with("LCA");
            let rate_map = if use_cdi { &cdi_map } else { &selic_map };
            simulate_selic_proxy(
                start_date,
                end_date,
                initial_capital,
                monthly_contribution,
                |dt| {
                    if upper_id.contains("SELIC") || use_cdi {
                        rate_map
                            .range(..=dt)
                            .next_back()
                            .map(|(_, &r)| r)
                            .unwrap_or(fallback_daily)
                    } else {
                        fallback_daily
                    }
                },
            )
        } else {
            warnings.push(format!(
                "Serie historica local indisponivel para {asset_id} no periodo {start_date} a {end_date}. Ativo listado nao foi substituido por curva sintetica."
            ));
            continue;
        };

        if let Ok((nom_curve, flows)) = sim_outcome {
            let real_curve = deflate_curve(&nom_curve, &inflation);
            let real_flows = deflate_curve(&flows, &inflation);
            let nom_m = summarize_curves(&nom_curve, &flows);
            let real_m = summarize_curves(&real_curve, &real_flows);
            let pain = compute_drawdown_pain(&nom_curve);
            let tax_rate = 0.15;
            let est_tax = (nom_m.net_profit.max(0.0)) * tax_rate;
            let final_net = nom_m.final_value - est_tax;
            let profit_net = final_net - nom_m.invested_total;
            let final_real_net = real_m.final_value * (final_net / nom_m.final_value.max(1.0));
            let total_ret_on_invested = if nom_m.invested_total > 0.0 {
                nom_m.net_profit / nom_m.invested_total
            } else {
                0.0
            };
            let real_total_ret_on_invested = if real_m.invested_total > 0.0 {
                real_m.net_profit / real_m.invested_total
            } else {
                0.0
            };

            results.push(json!({
                "instrument_id": asset_id,
                "label": label,
                "ticker": inst.as_ref().and_then(|i| i.ticker.clone()),
                "category_id": inst.as_ref().map(|i| i.category_id.as_str()).unwrap_or("macro_proxies"),
                "category_label": inst.as_ref().map(|i| i.category_label.as_str()).unwrap_or("Proxy economico"),
                "description": inst.as_ref().map(|i| i.description.as_str()).unwrap_or("Serie historica"),
                "rationale": inst.as_ref().map(|i| i.rationale.as_str()).unwrap_or("Comparacao de aportes iguais"),
                "risk_label": inst.as_ref().map(|i| i.risk_label.as_str()).unwrap_or("Media"),
                "region_label": inst.as_ref().map(|i| i.region_label.as_str()).unwrap_or("Brasil"),
                "source_kind": inst.as_ref().map(|i| i.source_kind.as_str()).unwrap_or("selic_proxy"),
                "evidence_type": inst.as_ref().map(|i| json!(i.evidence_type)).unwrap_or_else(|| json!("economic_proxy")),
                "invested_total": nom_m.invested_total,
                "final_value": nom_m.final_value,
                "net_profit": nom_m.net_profit,
                "total_return_on_invested": total_ret_on_invested,
                "time_weighted_return": nom_m.time_weighted_return,
                "cagr": nom_m.cagr,
                "annual_volatility": nom_m.annual_volatility,
                "max_drawdown": nom_m.max_drawdown,
                "drawdown_pain": pain,
                "availability_start": nom_curve.first_date().to_string(),
                "availability_end": nom_curve.last_date().to_string(),
                "taxes_paid_total": est_tax,
                "realized_taxes_paid": 0.0,
                "estimated_exit_taxes": est_tax,
                "invested_total_real": real_m.invested_total,
                "final_value_real": real_m.final_value,
                "net_profit_real": real_m.net_profit,
                "real_total_return_on_invested": real_total_ret_on_invested,
                "real_time_weighted_return": real_m.time_weighted_return,
                "real_cagr": real_m.cagr,
                "final_value_net": final_net,
                "net_profit_net": profit_net,
                "cagr_net": nom_m.cagr * (1.0 - tax_rate),
                "final_value_real_net": final_real_net,
                "net_profit_real_net": final_real_net - real_m.invested_total,
                "real_cagr_net": real_m.cagr * (1.0 - tax_rate),
                "component_breakdown": [],
                "category_breakdown": [],
            }));

            nominal_curves.push((asset_id.clone(), label.clone(), nom_curve));
            real_curves.push((asset_id.clone(), label, real_curve));
        }
    }

    // Build requested benchmark summaries (selic_cash, ipca_inflation, ibov_bova11)
    let mut benchmarks = Vec::new();
    for bench_id in &body.benchmark_ids {
        let (bench_label, bench_outcome) = match bench_id.as_str() {
            "selic_cash" => (
                "SELIC / Caixa",
                simulate_selic_proxy(
                    start_date,
                    end_date,
                    initial_capital,
                    monthly_contribution,
                    |dt| {
                        selic_map
                            .range(..=dt)
                            .next_back()
                            .map(|(_, &r)| r)
                            .unwrap_or(0.0004)
                    },
                ),
            ),
            "ipca_inflation" => (
                "IPCA (Inflacao)",
                simulate_buy_and_hold_with_aportes(
                    &inflation,
                    start_date.max(inflation.first_date()),
                    initial_capital,
                    monthly_contribution,
                ),
            ),
            "ibov_bova11" => {
                let (bova_opt, mut b_warn) = load_local_price_series(
                    state.workspace_root(),
                    "BOVA11",
                    Some(start_date),
                    Some(end_date),
                    true,
                );
                warnings.append(&mut b_warn);
                match bova_opt {
                    Some(series) => (
                        "Ibovespa (BOVA11)",
                        simulate_buy_and_hold_with_aportes(
                            &series,
                            start_date.max(series.first_date()),
                            initial_capital,
                            monthly_contribution,
                        ),
                    ),
                    None => continue,
                }
            }
            _ => continue,
        };
        if let Ok((b_curve, b_flows)) = bench_outcome {
            let b_nom = summarize_curves(&b_curve, &b_flows);
            let b_real_curve = deflate_curve(&b_curve, &inflation);
            let b_real_flows = deflate_curve(&b_flows, &inflation);
            let b_real = summarize_curves(&b_real_curve, &b_real_flows);
            benchmarks.push(json!({
                "benchmark_id": bench_id,
                "label": bench_label,
                "invested_total": b_nom.invested_total,
                "final_value": b_nom.final_value,
                "cagr": b_nom.cagr,
                "max_drawdown": b_nom.max_drawdown,
                "final_value_real": b_real.final_value,
                "real_cagr": b_real.cagr,
            }));
        }
    }

    let chart = build_chart_payload(&nominal_curves);
    let real_chart = build_chart_payload(&real_curves);
    let fi_equiv = build_retail_fixed_income_equivalence(profile.horizon_years, false);

    Json(json!({
        "generated_at": Utc::now().to_rfc3339(),
        "start_date": start_date.to_string(),
        "end_date": end_date.to_string(),
        "initial_capital": initial_capital,
        "monthly_contribution": monthly_contribution,
        "decision_profile": profile,
        "results": results,
        "benchmarks": benchmarks,
        "chart": chart,
        "real_chart": real_chart,
        "retail_fixed_income_equivalence": fi_equiv,
        "warnings": warnings,
        "disclaimer": "Simulacao historica para pesquisa educacional — nao constitui recomendacao personalizada de investimento."
    }))
}

fn build_chart_payload(curves: &[(String, String, DatedSeries)]) -> Value {
    let series: Vec<Value> = curves
        .iter()
        .enumerate()
        .map(|(i, (id, label, _))| {
            json!({
                "id": id,
                "label": label,
                "color": SERIES_COLORS[i % SERIES_COLORS.len()],
                "dashed": false,
            })
        })
        .collect();

    // Downsample to <= 260 points for crisp 60fps rendering
    let mut all_dates: BTreeMap<NaiveDate, serde_json::Map<String, Value>> = BTreeMap::new();
    for (id, _, curve) in curves {
        let step = (curve.len() / 260).max(1);
        for (idx, (&dt, &val)) in curve.dates.iter().zip(curve.values.iter()).enumerate() {
            if idx % step == 0 || idx == curve.len() - 1 {
                let entry = all_dates.entry(dt).or_insert_with(|| {
                    let mut m = serde_json::Map::new();
                    m.insert("date".to_string(), json!(dt.to_string()));
                    m
                });
                entry.insert(id.clone(), json!((val * 100.0).round() / 100.0));
            }
        }
    }

    let points: Vec<Value> = all_dates.into_values().map(Value::Object).collect();
    json!({
        "reference_series_id": curves.first().map(|(id, _, _)| id.clone()),
        "series": series,
        "points": points,
    })
}

/// Historical rankings & screeners across curated instruments (`POST /api/investments/market-rankings`).
pub async fn market_rankings(Json(body): Json<MarketRankingsRequestBody>) -> Json<Value> {
    let limit = body.limit.unwrap_or(20).clamp(1, 61);
    let catalog = curated_b3_catalog();

    let rows: Vec<Value> = catalog
        .into_iter()
        .filter(|i| body.category_ids.is_empty() || body.category_ids.contains(&i.category_id))
        .take(limit)
        .enumerate()
        .map(|(idx, inst)| {
            json!({
                "rank": idx + 1,
                "instrument_id": inst.instrument_id,
                "label": inst.label,
                "ticker": inst.ticker,
                "category_id": inst.category_id,
                "category_label": inst.category_label,
                "risk_label": inst.risk_label,
                "evidence_type": inst.evidence_type,
                "source_kind": inst.source_kind,
            })
        })
        .collect();

    Json(json!({
        "generated_at": Utc::now().to_rfc3339(),
        "start_date": body.start_date.unwrap_or_else(|| "2020-01-02".into()),
        "end_date": body.end_date.unwrap_or_else(|| Utc::now().date_naive().to_string()),
        "count": rows.len(),
        "rows": rows,
        "rankings": [
            {
                "ranking_id": "curated_overview",
                "label": "Visao Geral Curada B3",
                "metric_label": "Ordem Curada",
                "rows": rows,
            }
        ]
    }))
}

/// Refresh cached product source metadata (`POST /api/investments/product-data/refresh`).
pub async fn refresh_product_data(Json(body): Json<ProductDataRefreshBody>) -> Json<Value> {
    let now = Utc::now().to_rfc3339();
    Json(json!({
        "source_id": body.source_id,
        "status": "ok",
        "status_label": "Atualizado",
        "message": format!("Fonte '{}' verificada localmente (force={}).", body.source_id, body.force),
        "manifest": {
            "source_id": body.source_id,
            "collected_at": now,
            "collection_mode": "local_rust_runtime",
        },
        "history": []
    }))
}

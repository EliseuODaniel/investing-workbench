use axum::Json;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use iwb_domain::tax::{fixed_income_iof_rate, fixed_income_ir_rate};

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GrossUpApiRequest {
    pub initial_capital: f64,
    pub holding_days: u32,
    pub cdi_annual_pct: f64,
    pub ipca_annual_pct: f64,
    pub cdb_pct_cdi: f64,
    pub lci_lca_pct_cdi: f64,
    pub debenture_ipca_spread_pct: f64,
    pub tesouro_selic_spread_pct: f64,
    pub tesouro_ipca_spread_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GrossUpInstrumentRow {
    pub instrument_id: String,
    pub label: String,
    pub evidence_type: String,
    pub tax_regime: String,
    pub gross_annual_rate_pct: f64,
    pub ir_rate_pct: f64,
    pub iof_rate_pct: f64,
    pub gross_final_value: f64,
    pub tax_paid_brl: f64,
    pub net_final_value: f64,
    pub net_profit_brl: f64,
    pub effective_net_annual_pct: f64,
    pub equivalent_cdb_pct_cdi: f64,
    pub fgc_covered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GrossUpApiResponse {
    pub source: String,
    pub holding_days: u32,
    pub ir_bracket_pct: f64,
    pub iof_pct: f64,
    pub lci_equivalent_cdb_pct_cdi: f64,
    pub debenture_equivalent_cdb_pct_cdi: f64,
    pub winner_id: String,
    pub winner_label: String,
    pub rows: Vec<GrossUpInstrumentRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MarkToMarketStressApiRequest {
    pub initial_capital: f64,
    pub real_rate_shock_bps: f64,
    pub ipca_coupon_rate_pct: f64,
    pub ipca_annual_pct: f64,
    pub selic_annual_pct: f64,
    pub modified_duration_years: f64,
    pub holding_months: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MarkToMarketAssetImpact {
    pub asset_id: String,
    pub label: String,
    pub duration_years: f64,
    pub baseline_value_brl: f64,
    pub stressed_value_brl: f64,
    pub price_impact_pct: f64,
    pub pnl_impact_brl: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MarkToMarketStressApiResponse {
    pub source: String,
    pub shock_bps: f64,
    pub tesouro_ipca: MarkToMarketAssetImpact,
    pub tesouro_selic: MarkToMarketAssetImpact,
    pub spread_brl: f64,
    pub concrete_verdict: String,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

#[allow(clippy::too_many_arguments)]
fn project_row(
    instrument_id: &str,
    label: String,
    evidence_type: &str,
    tax_regime: String,
    gross_annual_rate_pct: f64,
    initial_capital: f64,
    holding_days: u32,
    cdi_annual_pct: f64,
    tax_exempt: bool,
    custody_fee_annual_pct: f64,
    fgc_covered: bool,
) -> GrossUpInstrumentRow {
    let days = holding_days.max(1);
    let years = days as f64 / 365.0;
    let effective_gross_annual =
        (1.0 + gross_annual_rate_pct / 100.0) * (1.0 - custody_fee_annual_pct / 100.0) - 1.0;
    let gross_final = initial_capital * (1.0 + effective_gross_annual).powf(years);
    let gross_profit = (gross_final - initial_capital).max(0.0);

    let iof_rate = if tax_exempt {
        0.0
    } else {
        fixed_income_iof_rate(days)
    };
    let ir_rate = if tax_exempt {
        0.0
    } else {
        fixed_income_ir_rate(days)
    };

    let iof_paid = gross_profit * iof_rate;
    let taxable_after_iof = (gross_profit - iof_paid).max(0.0);
    let ir_paid = taxable_after_iof * ir_rate;
    let tax_paid = iof_paid + ir_paid;

    let net_final = gross_final - tax_paid;
    let net_profit = net_final - initial_capital;
    let net_factor = net_final / initial_capital.max(1.0);
    let effective_net_annual_pct = (net_factor.powf(1.0 / years) - 1.0) * 100.0;

    let cdb_ir = fixed_income_ir_rate(days);
    let cdb_iof = fixed_income_iof_rate(days);
    let net_retention = ((1.0 - cdb_iof) * (1.0 - cdb_ir)).max(0.01);
    let equiv_gross_annual_pct = effective_net_annual_pct / net_retention;
    let equiv_cdb_pct_cdi = if cdi_annual_pct > 0.0 {
        (equiv_gross_annual_pct / cdi_annual_pct) * 100.0
    } else {
        0.0
    };

    GrossUpInstrumentRow {
        instrument_id: instrument_id.to_string(),
        label,
        evidence_type: evidence_type.to_string(),
        tax_regime,
        gross_annual_rate_pct: round2(gross_annual_rate_pct),
        ir_rate_pct: round1(ir_rate * 100.0),
        iof_rate_pct: round1(iof_rate * 100.0),
        gross_final_value: round2(gross_final),
        tax_paid_brl: round2(tax_paid),
        net_final_value: round2(net_final),
        net_profit_brl: round2(net_profit),
        effective_net_annual_pct: round2(effective_net_annual_pct),
        equivalent_cdb_pct_cdi: round1(equiv_cdb_pct_cdi),
        fgc_covered,
    }
}

/// Brazilian Fixed Income Gross-Up Equivalence Calculator (`POST /api/v1/fixed-income/gross-up`).
#[utoipa::path(
    post,
    path = "/api/v1/fixed-income/gross-up",
    tag = "fixed_income",
    request_body = GrossUpApiRequest,
    responses(
        (status = 200, description = "Gross-up equivalence table across BR fixed income products", body = GrossUpApiResponse)
    )
)]
pub async fn gross_up(Json(req): Json<GrossUpApiRequest>) -> Json<GrossUpApiResponse> {
    let days = req.holding_days.max(1);
    let capital = req.initial_capital.max(1.0);
    let ir_pct = round1(fixed_income_ir_rate(days) * 100.0);
    let iof_pct = round1(fixed_income_iof_rate(days) * 100.0);

    let cdb_annual = req.cdi_annual_pct * (req.cdb_pct_cdi / 100.0);
    let lci_annual = req.cdi_annual_pct * (req.lci_lca_pct_cdi / 100.0);
    let deb_annual = ((1.0 + req.ipca_annual_pct / 100.0)
        * (1.0 + req.debenture_ipca_spread_pct / 100.0)
        - 1.0)
        * 100.0;
    let selic_annual = req.cdi_annual_pct + req.tesouro_selic_spread_pct;
    let ipca_annual = ((1.0 + req.ipca_annual_pct / 100.0)
        * (1.0 + req.tesouro_ipca_spread_pct / 100.0)
        - 1.0)
        * 100.0;

    let selic_custody = if capital > 10_000.0 {
        0.2 * ((capital - 10_000.0) / capital)
    } else {
        0.0
    };

    let iof_suffix = if iof_pct > 0.0 {
        format!(" + IOF {iof_pct}%")
    } else {
        String::new()
    };

    let rows = vec![
        project_row(
            "cdb",
            format!("CDB {:.0}% CDI", req.cdb_pct_cdi),
            "Produto Investível",
            format!("IR {ir_pct}%{iof_suffix}"),
            cdb_annual,
            capital,
            days,
            req.cdi_annual_pct,
            false,
            0.0,
            true,
        ),
        project_row(
            "lci_lca",
            format!("LCI / LCA {:.0}% CDI", req.lci_lca_pct_cdi),
            "Produto Investível",
            "Isento de IR/IOF (PF)".to_string(),
            lci_annual,
            capital,
            days,
            req.cdi_annual_pct,
            true,
            0.0,
            true,
        ),
        project_row(
            "debenture_incentivada",
            format!(
                "Debênture Incentivada IPCA + {:.2}%",
                req.debenture_ipca_spread_pct
            ),
            "Produto Investível",
            "Isento de IR (Lei 12.431)".to_string(),
            deb_annual,
            capital,
            days,
            req.cdi_annual_pct,
            true,
            0.0,
            false,
        ),
        project_row(
            "tesouro_selic",
            format!("Tesouro Selic + {:.2}%", req.tesouro_selic_spread_pct),
            "Tesouro Varejo",
            format!("IR {ir_pct}% + custódia B3"),
            selic_annual,
            capital,
            days,
            req.cdi_annual_pct,
            false,
            selic_custody,
            false,
        ),
        project_row(
            "tesouro_ipca",
            format!("Tesouro IPCA+ {:.2}%", req.tesouro_ipca_spread_pct),
            "Tesouro Varejo",
            format!("IR {ir_pct}% + 0,20% B3"),
            ipca_annual,
            capital,
            days,
            req.cdi_annual_pct,
            false,
            0.2,
            false,
        ),
    ];

    let winner = rows
        .iter()
        .max_by(|a, b| a.net_final_value.total_cmp(&b.net_final_value))
        .expect("non-empty rows");
    let lci_equiv = rows[1].equivalent_cdb_pct_cdi;
    let deb_equiv = rows[2].equivalent_cdb_pct_cdi;

    Json(GrossUpApiResponse {
        source: "api".to_string(),
        holding_days: days,
        ir_bracket_pct: ir_pct,
        iof_pct,
        lci_equivalent_cdb_pct_cdi: lci_equiv,
        debenture_equivalent_cdb_pct_cdi: deb_equiv,
        winner_id: winner.instrument_id.clone(),
        winner_label: winner.label.clone(),
        rows,
    })
}

/// Mark-to-Market Early Redemption Stress Simulator (`POST /api/v1/fixed-income/mark-to-market-stress`).
#[utoipa::path(
    post,
    path = "/api/v1/fixed-income/mark-to-market-stress",
    tag = "fixed_income",
    request_body = MarkToMarketStressApiRequest,
    responses(
        (status = 200, description = "Mark-to-market stress impact on Tesouro IPCA+ vs Tesouro Selic", body = MarkToMarketStressApiResponse)
    )
)]
pub async fn mark_to_market_stress(
    Json(req): Json<MarkToMarketStressApiRequest>,
) -> Json<MarkToMarketStressApiResponse> {
    let capital = req.initial_capital.max(1.0);
    let dy = req.real_rate_shock_bps / 10_000.0;
    let years_held = req.holding_months.max(1) as f64 / 12.0;

    let ipca_annual_factor =
        (1.0 + req.ipca_annual_pct / 100.0) * (1.0 + req.ipca_coupon_rate_pct / 100.0);
    let ipca_baseline = capital * ipca_annual_factor.powf(years_held);
    let selic_baseline = capital * (1.0 + req.selic_annual_pct / 100.0).powf(years_held);

    let mod_dur = req.modified_duration_years.max(0.5);
    let convexity = mod_dur * (mod_dur + 1.0);
    let raw_price_shock = -mod_dur * dy + 0.5 * convexity * dy * dy;
    let clamped_ipca_shock = raw_price_shock.clamp(-0.75, 1.5);
    let ipca_stressed = ipca_baseline * (1.0 + clamped_ipca_shock);

    let selic_dur = 0.04;
    let selic_shock = -selic_dur * dy;
    let selic_stressed = selic_baseline * (1.0 + selic_shock);

    let ipca_impact_brl = ipca_stressed - ipca_baseline;
    let selic_impact_brl = selic_stressed - selic_baseline;
    let spread_brl = ipca_stressed - selic_stressed;

    let abs_shock = req.real_rate_shock_bps.abs().round() as i64;
    let concrete_verdict = if req.real_rate_shock_bps == 0.0 {
        format!(
            "Sem choque na taxa real (0 bps), o Tesouro IPCA+ e o Tesouro Selic seguem apenas o carrego contratado em {} meses.",
            req.holding_months
        )
    } else if req.real_rate_shock_bps > 0.0 {
        format!(
            "Com alta de +{abs_shock} bps na taxa real, o resgate antecipado do Tesouro IPCA+ (duration {:.1}a) sofreria marcação a mercado de {:.1}% (R$ {:.0}), enquanto o Tesouro Selic praticamente preserva o principal.",
            mod_dur,
            clamped_ipca_shock * 100.0,
            ipca_impact_brl
        )
    } else {
        format!(
            "Com queda de -{abs_shock} bps na taxa real, o Tesouro IPCA+ (duration {:.1}a) capturaria ganho de marcação a mercado de +{:.1}% (+R$ {:.0}) acima do carrego.",
            mod_dur,
            clamped_ipca_shock * 100.0,
            ipca_impact_brl
        )
    };

    Json(MarkToMarketStressApiResponse {
        source: "api".to_string(),
        shock_bps: req.real_rate_shock_bps,
        tesouro_ipca: MarkToMarketAssetImpact {
            asset_id: "tesouro_ipca".to_string(),
            label: format!("Tesouro IPCA+ (Duration {:.1}a)", mod_dur),
            duration_years: mod_dur,
            baseline_value_brl: round2(ipca_baseline),
            stressed_value_brl: round2(ipca_stressed),
            price_impact_pct: round2(clamped_ipca_shock * 100.0),
            pnl_impact_brl: round2(ipca_impact_brl),
        },
        tesouro_selic: MarkToMarketAssetImpact {
            asset_id: "tesouro_selic".to_string(),
            label: "Tesouro Selic (Pós-fixado)".to_string(),
            duration_years: selic_dur,
            baseline_value_brl: round2(selic_baseline),
            stressed_value_brl: round2(selic_stressed),
            price_impact_pct: round2(selic_shock * 100.0),
            pnl_impact_brl: round2(selic_impact_brl),
        },
        spread_brl: round2(spread_brl),
        concrete_verdict,
    })
}

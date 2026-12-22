use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{DomainError, DomainResult};
use crate::tax::{fixed_income_exit_taxes, fixed_income_iof_rate, fixed_income_ir_rate};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FixedIncomeIndex {
    Selic,
    Cdi,
    Ipca,
    Prefixado,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FixedIncomeInstrument {
    pub instrument_id: String,
    pub name: String,
    pub index: FixedIncomeIndex,
    pub spread_pct: f64,
    pub index_multiplier_pct: Option<f64>,
    pub maturity_date: Option<NaiveDate>,
    pub tax_exempt: bool,
    pub fgc_covered: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FixedIncomeProjectionRequest {
    pub instrument: FixedIncomeInstrument,
    pub initial_capital: f64,
    pub monthly_contribution: f64,
    pub business_days: u32,
    pub assumed_annual_index_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FixedIncomeProjectionResult {
    pub gross_final_value: f64,
    pub estimated_tax: f64,
    pub net_final_value: f64,
    pub effective_annual_net_rate_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TesouroDiretoQuote {
    pub title_name: String,
    pub maturity_date: NaiveDate,
    pub buy_rate_pct: f64,
    pub sell_rate_pct: f64,
    pub unit_price_brl: f64,
    pub reference_date: NaiveDate,
}

/// Project a fixed-income instrument over `business_days` with optional monthly contributions.
pub fn project_fixed_income(req: &FixedIncomeProjectionRequest) -> FixedIncomeProjectionResult {
    let annual_index = req.assumed_annual_index_pct / 100.0;
    let spread = req.instrument.spread_pct / 100.0;
    let annual_rate = match req.instrument.index {
        FixedIncomeIndex::Prefixado => spread,
        FixedIncomeIndex::Ipca => (1.0 + annual_index) * (1.0 + spread) - 1.0,
        FixedIncomeIndex::Selic | FixedIncomeIndex::Cdi => {
            let mult = req.instrument.index_multiplier_pct.unwrap_or(100.0) / 100.0;
            annual_index * mult + spread
        }
    };
    let daily_rate = (1.0 + annual_rate.max(-0.99)).powf(1.0 / 252.0) - 1.0;
    let bdays = req.business_days.max(1);
    let mut equity = req.initial_capital.max(0.0);
    let mut contributed = equity;
    for day in 1..=bdays {
        if day > 1 && day % 21 == 1 && req.monthly_contribution > 0.0 {
            equity += req.monthly_contribution;
            contributed += req.monthly_contribution;
        }
        equity *= 1.0 + daily_rate;
    }

    let calendar_days = ((bdays as f64) * 365.25 / 252.0).round().max(1.0) as u32;
    let estimated_tax = if req.instrument.tax_exempt {
        0.0
    } else {
        fixed_income_exit_taxes(contributed, equity, calendar_days)
    };
    let net_final_value = equity - estimated_tax;
    let years = (bdays as f64 / 252.0).max(1.0 / 252.0);
    let effective_annual_net_rate_pct = if contributed > 0.0 && net_final_value > 0.0 {
        ((net_final_value / contributed).powf(1.0 / years) - 1.0) * 100.0
    } else {
        0.0
    };

    FixedIncomeProjectionResult {
        gross_final_value: equity,
        estimated_tax,
        net_final_value,
        effective_annual_net_rate_pct,
    }
}

// ---------------------------------------------------------------------------
// 1. Retail Fixed-Income Gross-Up Equivalence Calculator
// ---------------------------------------------------------------------------

pub const REFERENCE_CDI_ANNUAL_RATE: f64 = 0.105;
pub const DEFAULT_TAX_EXEMPT_CDI_RATES: [f64; 5] = [0.80, 0.85, 0.90, 0.95, 1.00];
pub const DEFAULT_TAX_EXEMPT_PRODUCTS: [&str; 2] = ["LCI/LCA", "Debenture incentivada"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct GrossUpEquivalenceRow {
    pub holding_days: u32,
    pub holding_years: f64,
    pub tax_exempt_product: String,
    pub tax_exempt_pct_cdi: f64,
    pub tax_exempt_annual_rate: f64,
    pub ir_rate: f64,
    pub iof_rate: f64,
    pub net_gain_retention: f64,
    pub equivalent_cdb_pct_cdi: f64,
    pub equivalent_cdb_annual_rate: f64,
    pub interpretation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TaxableProductExample {
    pub product_id: String,
    pub label: String,
    pub holding_days: u32,
    pub gross_pct_cdi: f64,
    pub annual_fee_rate: f64,
    pub gross_annual_rate: f64,
    pub ir_rate: f64,
    pub iof_rate: f64,
    pub net_annual_rate: f64,
    pub net_pct_cdi: f64,
    pub liquidity: String,
    pub credit_note: String,
    pub interpretation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RetailFixedIncomeEquivalenceReport {
    pub title: String,
    pub plain_language_summary: String,
    pub reference_cdi_annual_rate: f64,
    pub profile_horizon_days: u32,
    pub profile_horizon_label: String,
    pub uses_fixed_income_backtest: bool,
    pub rows: Vec<GrossUpEquivalenceRow>,
    pub taxable_product_examples: Vec<TaxableProductExample>,
    pub assumptions: Vec<String>,
    pub next_steps: Vec<String>,
}

/// Interactive gross-up calculator input for custom CDI, holding days, and product comparison.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InteractiveGrossUpRequest {
    pub reference_cdi_annual_rate: f64,
    pub holding_days: u32,
    pub tax_exempt_pct_cdi: f64,
    pub tax_exempt_product: String,
    #[serde(default)]
    pub di_fund_admin_fee_annual: f64,
    #[serde(default = "default_tesouro_selic_pct_cdi")]
    pub tesouro_selic_pct_cdi: f64,
}

fn default_tesouro_selic_pct_cdi() -> f64 {
    0.98
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct InteractiveGrossUpResult {
    pub equivalence: GrossUpEquivalenceRow,
    pub comparable_taxable_products: Vec<TaxableProductExample>,
}

pub fn build_equivalence_row(
    holding_days: u32,
    tax_exempt_product: &str,
    tax_exempt_pct_cdi: f64,
    reference_cdi_annual_rate: f64,
) -> GrossUpEquivalenceRow {
    let years = (holding_days as f64 / 365.25).max(1.0 / 365.25);
    let ir_rate = fixed_income_ir_rate(holding_days);
    let iof_rate = fixed_income_iof_rate(holding_days);
    let net_gain_retention = (1.0 - iof_rate) * (1.0 - ir_rate);
    let tax_exempt_annual_rate = reference_cdi_annual_rate * tax_exempt_pct_cdi;
    let tax_exempt_final_factor = (1.0 + tax_exempt_annual_rate).powf(years);
    let taxable_gross_final_factor =
        1.0 + ((tax_exempt_final_factor - 1.0) / net_gain_retention.max(1e-9));
    let equivalent_cdb_annual_rate = taxable_gross_final_factor.powf(1.0 / years) - 1.0;
    let equivalent_cdb_pct_cdi = if reference_cdi_annual_rate > 0.0 {
        equivalent_cdb_annual_rate / reference_cdi_annual_rate
    } else {
        0.0
    };

    GrossUpEquivalenceRow {
        holding_days,
        holding_years: years,
        tax_exempt_product: tax_exempt_product.to_string(),
        tax_exempt_pct_cdi,
        tax_exempt_annual_rate,
        ir_rate,
        iof_rate,
        net_gain_retention,
        equivalent_cdb_pct_cdi,
        equivalent_cdb_annual_rate,
        interpretation: format!(
            "Uma {tax_exempt_product} a {:.0}% do CDI por {holding_days} dias equivale aproximadamente a um CDB a {:.0}% do CDI.",
            tax_exempt_pct_cdi * 100.0,
            equivalent_cdb_pct_cdi * 100.0
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_taxable_product_example(
    holding_days: u32,
    reference_cdi_annual_rate: f64,
    product_id: &str,
    label: &str,
    gross_pct_cdi: f64,
    annual_fee_rate: f64,
    liquidity: &str,
    credit_note: &str,
) -> TaxableProductExample {
    let years = (holding_days as f64 / 365.25).max(1.0 / 365.25);
    let ir_rate = fixed_income_ir_rate(holding_days);
    let iof_rate = fixed_income_iof_rate(holding_days);
    let gross_annual_rate = (reference_cdi_annual_rate * gross_pct_cdi - annual_fee_rate).max(0.0);
    let gross_final_factor = (1.0 + gross_annual_rate).powf(years);
    let gross_gain = (gross_final_factor - 1.0).max(0.0);
    let iof_tax = gross_gain * iof_rate;
    let ir_tax = (gross_gain - iof_tax).max(0.0) * ir_rate;
    let net_gain = (gross_gain - iof_tax - ir_tax).max(0.0);
    let net_final_factor = 1.0 + net_gain;
    let net_annual_rate = net_final_factor.powf(1.0 / years) - 1.0;
    let net_pct_cdi = if reference_cdi_annual_rate > 0.0 {
        net_annual_rate / reference_cdi_annual_rate
    } else {
        0.0
    };

    TaxableProductExample {
        product_id: product_id.to_string(),
        label: label.to_string(),
        holding_days,
        gross_pct_cdi,
        annual_fee_rate,
        gross_annual_rate,
        ir_rate,
        iof_rate,
        net_annual_rate,
        net_pct_cdi,
        liquidity: liquidity.to_string(),
        credit_note: credit_note.to_string(),
        interpretation: format!(
            "{label} entrega aproximadamente {:.0}% do CDI liquido em {holding_days} dias, antes de spreads, come-cotas ou detalhes da oferta.",
            net_pct_cdi * 100.0
        ),
    }
}

/// Build the didactic retail CDB vs LCI/LCA/Debenture after-tax equivalence table.
pub fn build_retail_fixed_income_equivalence(
    horizon_years: u16,
    uses_fixed_income_backtest: bool,
) -> RetailFixedIncomeEquivalenceReport {
    let profile_horizon_years = if horizon_years == 0 { 5 } else { horizon_years };
    let profile_holding_days = ((profile_horizon_years as f64 * 365.25).round() as u32).max(30);
    let mut horizons = BTreeSet::from([180u32, 360, 720, profile_holding_days]);
    let horizons_vec: Vec<u32> = horizons.split_off(&0).into_iter().collect();

    let mut rows = Vec::with_capacity(horizons_vec.len() * 10);
    for holding_days in horizons_vec {
        for product in DEFAULT_TAX_EXEMPT_PRODUCTS {
            for pct_cdi in DEFAULT_TAX_EXEMPT_CDI_RATES {
                rows.push(build_equivalence_row(
                    holding_days,
                    product,
                    pct_cdi,
                    REFERENCE_CDI_ANNUAL_RATE,
                ));
            }
        }
    }

    let taxable_product_examples = vec![
        build_taxable_product_example(
            profile_holding_days,
            REFERENCE_CDI_ANNUAL_RATE,
            "cdb_liquidez_diaria_100_cdi",
            "CDB liquidez diaria 100% CDI",
            1.00,
            0.0,
            "D+0/D+1, conforme emissor",
            "Risco de credito do emissor, normalmente com FGC ate limites aplicaveis.",
        ),
        build_taxable_product_example(
            profile_holding_days,
            REFERENCE_CDI_ANNUAL_RATE,
            "tesouro_selic_proxy",
            "Tesouro Selic como referencia de varejo",
            0.98,
            0.0,
            "Liquidez diaria via Tesouro Direto, sujeita a calendario e spread/preco.",
            "Risco soberano e marcacao a mercado geralmente baixa, mas nao nula.",
        ),
        build_taxable_product_example(
            profile_holding_days,
            REFERENCE_CDI_ANNUAL_RATE,
            "fundo_di_025_fee",
            "Fundo DI 100% CDI com taxa 0,25% a.a.",
            1.00,
            0.0025,
            "Liquidez depende do fundo; pode haver D+0, D+1 ou mais.",
            "Risco de carteira, taxa de administracao e possivel come-cotas nao modelado.",
        ),
        build_taxable_product_example(
            profile_holding_days,
            REFERENCE_CDI_ANNUAL_RATE,
            "fundo_di_100_fee",
            "Fundo DI 100% CDI com taxa 1,00% a.a.",
            1.00,
            0.01,
            "Liquidez depende do fundo; taxa alta pode consumir parte relevante do CDI.",
            "Risco de carteira, taxa de administracao e possivel come-cotas nao modelado.",
        ),
    ];

    RetailFixedIncomeEquivalenceReport {
        title: "Equivalencia liquida em renda fixa de varejo".to_string(),
        plain_language_summary: "Esta tabela responde uma pergunta pratica: quanto um CDB tributado precisaria pagar em % do CDI para empatar, depois de IR e IOF, com uma LCI/LCA isenta.".to_string(),
        reference_cdi_annual_rate: REFERENCE_CDI_ANNUAL_RATE,
        profile_horizon_days: profile_holding_days,
        profile_horizon_label: format!("{profile_horizon_years} ano(s), conforme o perfil de decisao"),
        uses_fixed_income_backtest,
        rows,
        taxable_product_examples,
        assumptions: vec![
            "LCI/LCA e debenture incentivada sao tratadas como isentas de IR para pessoa fisica.".to_string(),
            "CDB e Tesouro seguem IR regressivo sobre o ganho e IOF para resgates antes de 30 dias.".to_string(),
            "Exemplos de Tesouro Selic e fundos DI usam percentuais aproximados do CDI e taxas informadas como premissas didaticas, nao como oferta real.".to_string(),
            "A conta usa uma taxa CDI anual de referencia e nao busca ofertas reais de mercado.".to_string(),
            "Nao inclui FGC, risco de credito, carencia, liquidez secundaria, spread ou aporte minimo.".to_string(),
        ],
        next_steps: vec![
            "Permitir editar CDI esperado, prazo e percentual do CDI.".to_string(),
            "Adicionar CDB com liquidez diaria, CDB no vencimento, LCI/LCA com carencia e debentures incentivadas.".to_string(),
            "Comparar equivalencia liquida contra Tesouro Selic e fundos DI com taxa de administracao.".to_string(),
        ],
    }
}

/// Interactive gross-up calculator comparing an exempt instrument against CDB, Tesouro Selic, and DI fund.
pub fn calculate_gross_up_equivalence(req: &InteractiveGrossUpRequest) -> InteractiveGrossUpResult {
    let cdi = req.reference_cdi_annual_rate.max(0.0001);
    let days = req.holding_days.max(1);
    let equivalence = build_equivalence_row(days, &req.tax_exempt_product, req.tax_exempt_pct_cdi, cdi);
    let comparable_taxable_products = vec![
        build_taxable_product_example(
            days,
            cdi,
            "cdb_100_cdi",
            "CDB 100% CDI",
            1.0,
            0.0,
            "D+0/D+1 conforme emissor",
            "Risco bancario com cobertura FGC ate o limite.",
        ),
        build_taxable_product_example(
            days,
            cdi,
            "cdb_equivalent",
            "CDB Equivalente (Gross-Up)",
            equivalence.equivalent_cdb_pct_cdi,
            0.0,
            "D+0 ou vencimento",
            "Taxa bruta necessaria em CDB para empatar liquido com o titulo isento.",
        ),
        build_taxable_product_example(
            days,
            cdi,
            "tesouro_selic",
            "Tesouro Selic",
            req.tesouro_selic_pct_cdi,
            0.0,
            "Liquidez diaria (D+1 Tesouro Direto)",
            "Risco soberano, taxa B3 isenta ate R$ 10k.",
        ),
        build_taxable_product_example(
            days,
            cdi,
            "fundo_di_custom",
            "Fundo DI 100% CDI",
            1.0,
            req.di_fund_admin_fee_annual.max(0.0),
            "D+0/D+1 conforme regulamento",
            "Sujeito a taxa de administracao e come-cotas semestral.",
        ),
    ];
    InteractiveGrossUpResult {
        equivalence,
        comparable_taxable_products,
    }
}

// ---------------------------------------------------------------------------
// 2. Interactive Mark-to-Market Early Redemption Stress Simulator
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MtmBondKind {
    TesouroIpcaPlus,
    TesouroPrefixado,
    TesouroSelic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MtmStressRequest {
    pub bond_kind: MtmBondKind,
    pub invested_amount: f64,
    /// Annual yield at purchase (decimal, e.g. 0.065 for IPCA+ 6.5%, 0.125 for Prefixado 12.5%).
    pub purchase_annual_rate: f64,
    /// Remaining years to maturity at the shock date.
    pub years_to_maturity: f64,
    /// Holding days elapsed before early redemption (for regressive IR/IOF).
    pub holding_days: u32,
    /// Optional explicit rate shocks in basis points (e.g. `[-200, -100, -50, 0, 50, 100, 200]`).
    #[serde(default = "default_mtm_shocks_bps")]
    pub shocks_bps: Vec<i32>,
}

fn default_mtm_shocks_bps() -> Vec<i32> {
    vec![-200, -100, -50, 0, 50, 100, 200]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MtmStressScenario {
    pub shock_bps: i32,
    pub shocked_annual_rate: f64,
    pub exact_price_change_pct: f64,
    pub duration_convexity_change_pct: f64,
    pub gross_redemption_value: f64,
    pub unrealized_pnl_brl: f64,
    pub exit_tax_brl: f64,
    pub net_early_redemption_value: f64,
    pub selic_reference_net_value: f64,
    pub advantage_vs_selic_brl: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MtmStressResult {
    pub bond_kind: MtmBondKind,
    pub invested_amount: f64,
    pub purchase_annual_rate: f64,
    pub years_to_maturity: f64,
    pub modified_duration: f64,
    pub convexity: f64,
    pub hold_to_maturity_gross_value: f64,
    pub scenarios: Vec<MtmStressScenario>,
    pub methodology: String,
}

/// Simulate early-redemption mark-to-market price shocks (`±Δbps`) using exact zero-coupon repricing
/// alongside modified duration + convexity approximation, compared against a Tesouro Selic reference.
pub fn simulate_mtm_stress(req: &MtmStressRequest) -> MtmStressResult {
    let principal = req.invested_amount.max(0.0);
    let y0 = req.purchase_annual_rate.max(0.0001);
    let t = req.years_to_maturity.max(0.05);
    let holding_days = req.holding_days.max(1);

    // For Tesouro Selic, effective duration is ~0.05y (near-zero mark-to-market sensitivity).
    let effective_macaulay = match req.bond_kind {
        MtmBondKind::TesouroSelic => 0.05_f64.min(t),
        MtmBondKind::TesouroIpcaPlus | MtmBondKind::TesouroPrefixado => t,
    };
    let modified_duration = effective_macaulay / (1.0 + y0);
    let convexity = effective_macaulay * (effective_macaulay + 1.0) / (1.0 + y0).powi(2);

    // Hold-to-maturity gross value at purchase yield.
    let hold_to_maturity_gross_value = principal * (1.0 + y0).powf(t);

    // Accrued Selic reference over `holding_days` at REFERENCE_CDI_ANNUAL_RATE.
    let elapsed_years = holding_days as f64 / 365.25;
    let selic_gross = principal * (1.0 + REFERENCE_CDI_ANNUAL_RATE).powf(elapsed_years);
    let selic_tax = fixed_income_exit_taxes(principal, selic_gross, holding_days);
    let selic_net = selic_gross - selic_tax;

    let shocks = if req.shocks_bps.is_empty() {
        default_mtm_shocks_bps()
    } else {
        req.shocks_bps.clone()
    };

    let scenarios = shocks
        .into_iter()
        .map(|shock_bps| {
            let dy = (shock_bps as f64) / 10_000.0;
            let y1 = (y0 + dy).max(0.0001);

            // Exact zero-coupon repricing ratio: ((1 + y0) / (1 + y1))^T - 1
            let exact_ratio = ((1.0 + y0) / (1.0 + y1)).powf(effective_macaulay) - 1.0;
            // Second-order Taylor approximation: -D_mod * dy + 0.5 * C * dy^2
            let approx_ratio = -modified_duration * dy + 0.5 * convexity * dy * dy;

            let gross_redemption = (principal * (1.0 + exact_ratio)).max(0.0);
            let unrealized_pnl = gross_redemption - principal;
            let exit_tax = fixed_income_exit_taxes(principal, gross_redemption, holding_days);
            let net_redemption = gross_redemption - exit_tax;

            MtmStressScenario {
                shock_bps,
                shocked_annual_rate: y1,
                exact_price_change_pct: exact_ratio * 100.0,
                duration_convexity_change_pct: approx_ratio * 100.0,
                gross_redemption_value: gross_redemption,
                unrealized_pnl_brl: unrealized_pnl,
                exit_tax_brl: exit_tax,
                net_early_redemption_value: net_redemption,
                selic_reference_net_value: selic_net,
                advantage_vs_selic_brl: net_redemption - selic_net,
            }
        })
        .collect();

    MtmStressResult {
        bond_kind: req.bond_kind,
        invested_amount: principal,
        purchase_annual_rate: y0,
        years_to_maturity: t,
        modified_duration,
        convexity,
        hold_to_maturity_gross_value,
        scenarios,
        methodology: "Simula choques instantaneos de taxa (±bps) via reprecificacao exata de titulo zero-cupom e aproximacao de duration modificada + convexidade, aplicando IR regressivo e IOF sobre resgate antecipado.".to_string(),
    }
}

// ---------------------------------------------------------------------------
// 3. Tesouro Direto Rolling Strategy & Semiannual Coupon Cash Flows
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TesouroDiretoStrategyDefinition {
    pub instrument_id: String,
    pub title_type: String,
    pub family_id: String,
    pub family_label: String,
    pub target_duration_years: Option<f64>,
    pub min_years_to_maturity: Option<f64>,
    pub max_years_to_maturity: Option<f64>,
    pub selection_rule: String,
}

pub fn get_tesouro_direto_strategy_definition(
    instrument_id: &str,
) -> Option<TesouroDiretoStrategyDefinition> {
    let def = match instrument_id {
        "TD_SELIC" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_SELIC".into(),
            title_type: "Tesouro Selic".into(),
            family_id: "post_fixed".into(),
            family_label: "Tesouro Selic / pos-fixado".into(),
            target_duration_years: None,
            min_years_to_maturity: None,
            max_years_to_maturity: None,
            selection_rule: "shortest_maturity".into(),
        },
        "TD_PREFIXADO_2A" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_PREFIXADO_2A".into(),
            title_type: "Tesouro Prefixado".into(),
            family_id: "prefixado".into(),
            family_label: "Tesouro Prefixado".into(),
            target_duration_years: Some(2.0),
            min_years_to_maturity: Some(1.5),
            max_years_to_maturity: Some(2.5),
            selection_rule: "closest_duration".into(),
        },
        "TD_PREFIXADO_3A" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_PREFIXADO_3A".into(),
            title_type: "Tesouro Prefixado".into(),
            family_id: "prefixado".into(),
            family_label: "Tesouro Prefixado".into(),
            target_duration_years: Some(3.0),
            min_years_to_maturity: Some(2.5),
            max_years_to_maturity: Some(3.5),
            selection_rule: "closest_duration".into(),
        },
        "TD_PREFIXADO_5A" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_PREFIXADO_5A".into(),
            title_type: "Tesouro Prefixado".into(),
            family_id: "prefixado".into(),
            family_label: "Tesouro Prefixado".into(),
            target_duration_years: Some(5.0),
            min_years_to_maturity: Some(4.0),
            max_years_to_maturity: Some(6.0),
            selection_rule: "closest_duration".into(),
        },
        "TD_IPCA_2A" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_IPCA_2A".into(),
            title_type: "Tesouro IPCA+".into(),
            family_id: "ipca_plus".into(),
            family_label: "Tesouro IPCA+ / juros reais".into(),
            target_duration_years: Some(2.0),
            min_years_to_maturity: Some(1.5),
            max_years_to_maturity: Some(2.5),
            selection_rule: "closest_duration".into(),
        },
        "TD_IPCA_3A" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_IPCA_3A".into(),
            title_type: "Tesouro IPCA+".into(),
            family_id: "ipca_plus".into(),
            family_label: "Tesouro IPCA+ / juros reais".into(),
            target_duration_years: Some(3.0),
            min_years_to_maturity: Some(2.5),
            max_years_to_maturity: Some(3.5),
            selection_rule: "closest_duration".into(),
        },
        "TD_IPCA_5A" => TesouroDiretoStrategyDefinition {
            instrument_id: "TD_IPCA_5A".into(),
            title_type: "Tesouro IPCA+".into(),
            family_id: "ipca_plus".into(),
            family_label: "Tesouro IPCA+ / juros reais".into(),
            target_duration_years: Some(5.0),
            min_years_to_maturity: Some(4.0),
            max_years_to_maturity: Some(6.0),
            selection_rule: "closest_duration".into(),
        },
        _ => return None,
    };
    Some(def)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TesouroQuoteRow {
    pub title_type: String,
    pub maturity_date: NaiveDate,
    pub date: NaiveDate,
    pub investor_sell_rate: f64,
    pub investor_buy_rate: f64,
    pub investor_sell_price: f64,
    pub investor_buy_price: f64,
    pub base_price: f64,
    pub years_to_maturity: f64,
    pub title_key: String,
}

#[derive(Debug, Clone)]
struct TesouroLot {
    quantity: f64,
    buy_date: NaiveDate,
    buy_price: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TesouroRollingMetadata {
    pub study_id: String,
    pub title_type: String,
    pub family_id: String,
    pub family_label: String,
    pub target_duration_years: Option<f64>,
    pub selection_rule: String,
    pub roll_count: usize,
    pub cash_drag_note: String,
    pub tax_model: String,
    pub realized_taxes: f64,
    pub estimated_exit_taxes: f64,
    pub total_taxes: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TesouroRollingSimulation {
    pub dates: Vec<NaiveDate>,
    pub gross_equity: Vec<f64>,
    pub flow_curve: Vec<f64>,
    pub net_equity: Vec<f64>,
    pub metadata: TesouroRollingMetadata,
}

fn build_monthly_schedule(
    dates: &[NaiveDate],
    initial_capital: f64,
    monthly_contribution: f64,
) -> BTreeMap<NaiveDate, f64> {
    let mut schedule = BTreeMap::new();
    if dates.is_empty() {
        return schedule;
    }
    let first = dates[0];
    schedule.insert(first, initial_capital);
    if monthly_contribution <= 0.0 {
        return schedule;
    }
    let mut seen = BTreeSet::new();
    seen.insert((first.year(), first.month()));
    for &dt in &dates[1..] {
        let ym = (dt.year(), dt.month());
        if seen.insert(ym) {
            *schedule.entry(dt).or_insert(0.0) += monthly_contribution;
        }
    }
    schedule
}

fn quote_fits_strategy(quote: &TesouroQuoteRow, def: &TesouroDiretoStrategyDefinition) -> bool {
    if def.selection_rule == "shortest_maturity" {
        return quote.years_to_maturity > 0.25;
    }
    if let Some(min_y) = def.min_years_to_maturity {
        if quote.years_to_maturity < min_y {
            return false;
        }
    }
    if let Some(max_y) = def.max_years_to_maturity {
        if quote.years_to_maturity > max_y {
            return false;
        }
    }
    true
}

fn select_tesouro_candidate<'a>(
    quotes: &'a [&'a TesouroQuoteRow],
    def: &TesouroDiretoStrategyDefinition,
) -> Option<&'a TesouroQuoteRow> {
    if quotes.is_empty() {
        return None;
    }
    if def.selection_rule == "shortest_maturity" {
        let mut eligible: Vec<&TesouroQuoteRow> = quotes
            .iter()
            .copied()
            .filter(|q| q.years_to_maturity > 0.25)
            .collect();
        if eligible.is_empty() {
            return None;
        }
        eligible.sort_by(|a, b| {
            a.years_to_maturity
                .total_cmp(&b.years_to_maturity)
                .then_with(|| a.maturity_date.cmp(&b.maturity_date))
        });
        return eligible.first().copied();
    }

    let mut eligible: Vec<&TesouroQuoteRow> = quotes
        .iter()
        .copied()
        .filter(|q| {
            let min_ok = def
                .min_years_to_maturity
                .map(|m| q.years_to_maturity >= m)
                .unwrap_or(true);
            let max_ok = def
                .max_years_to_maturity
                .map(|m| q.years_to_maturity <= m)
                .unwrap_or(true);
            min_ok && max_ok
        })
        .collect();
    if eligible.is_empty() {
        eligible = quotes.to_vec();
    }
    let target = def.target_duration_years.unwrap_or(0.0);
    eligible.sort_by(|a, b| {
        let gap_a = (a.years_to_maturity - target).abs();
        let gap_b = (b.years_to_maturity - target).abs();
        gap_a
            .total_cmp(&gap_b)
            .then_with(|| a.years_to_maturity.total_cmp(&b.years_to_maturity))
            .then_with(|| a.maturity_date.cmp(&b.maturity_date))
    });
    eligible.first().copied()
}

/// Simulate a rolling Tesouro Direto strategy over historical quotes with explicit regressive IR + IOF.
pub fn simulate_tesouro_rolling_strategy(
    instrument_id: &str,
    quotes: &[TesouroQuoteRow],
    start_date: NaiveDate,
    end_date: NaiveDate,
    initial_capital: f64,
    monthly_contribution: f64,
) -> DomainResult<TesouroRollingSimulation> {
    let def = get_tesouro_direto_strategy_definition(instrument_id).ok_or_else(|| {
        DomainError::NotFound(format!(
            "Estrategia de Tesouro Direto desconhecida: {instrument_id}"
        ))
    })?;

    let filtered: Vec<&TesouroQuoteRow> = quotes
        .iter()
        .filter(|q| q.title_type == def.title_type && q.date >= start_date && q.date <= end_date)
        .collect();
    if filtered.is_empty() {
        return Err(DomainError::InvalidInput(format!(
            "Sem cotacoes de {} no periodo solicitado.",
            def.title_type
        )));
    }

    let mut by_date: BTreeMap<NaiveDate, Vec<&TesouroQuoteRow>> = BTreeMap::new();
    let mut last_available_by_title: BTreeMap<String, NaiveDate> = BTreeMap::new();
    for q in filtered {
        by_date.entry(q.date).or_default().push(q);
        let entry = last_available_by_title
            .entry(q.title_key.clone())
            .or_insert(q.date);
        if q.date > *entry {
            *entry = q.date;
        }
    }

    let dates: Vec<NaiveDate> = by_date.keys().copied().collect();
    let last_date = *dates.last().expect("non-empty");
    let schedule = build_monthly_schedule(&dates, initial_capital, monthly_contribution);

    let mut active_title_key: Option<String> = None;
    let mut gross_cash = 0.0_f64;
    let mut net_cash = 0.0_f64;
    let mut gross_lots: Vec<TesouroLot> = Vec::new();
    let mut net_lots: Vec<TesouroLot> = Vec::new();
    let mut gross_equity_values = Vec::with_capacity(dates.len());
    let mut net_equity_values = Vec::with_capacity(dates.len());
    let mut flow_values = Vec::with_capacity(dates.len());
    let mut realized_taxes = 0.0_f64;
    let mut roll_count = 0usize;
    let mut last_estimated_exit_taxes = 0.0_f64;

    for &dt in &dates {
        let flow = schedule.get(&dt).copied().unwrap_or(0.0);
        gross_cash += flow;
        net_cash += flow;

        let day_quotes = &by_date[&dt];
        let resolve = |key: &Option<String>| -> Option<&TesouroQuoteRow> {
            let k = key.as_ref()?;
            day_quotes.iter().copied().find(|q| &q.title_key == k)
        };

        let mut current_quote = resolve(&active_title_key);
        let should_roll = match (&active_title_key, current_quote) {
            (None, _) | (_, None) => true,
            (Some(key), Some(q)) => {
                let at_last_avail = last_available_by_title.get(key) == Some(&dt) && dt != last_date;
                at_last_avail || !quote_fits_strategy(q, &def)
            }
        };

        if should_roll {
            if let Some(q) = current_quote {
                if !gross_lots.is_empty() {
                    let sell_price = q.investor_sell_price;
                    gross_cash += gross_lots.iter().map(|l| l.quantity * sell_price).sum::<f64>();
                    let mut net_proceeds = 0.0;
                    let mut taxes_paid = 0.0;
                    for lot in &net_lots {
                        let gp = lot.quantity * sell_price;
                        let days = (dt - lot.buy_date).num_days().max(1) as u32;
                        let tx = fixed_income_exit_taxes(lot.quantity * lot.buy_price, gp, days);
                        net_proceeds += gp - tx;
                        taxes_paid += tx;
                    }
                    net_cash += net_proceeds;
                    realized_taxes += taxes_paid;
                    gross_lots.clear();
                    net_lots.clear();
                    if active_title_key.is_some() {
                        roll_count += 1;
                    }
                }
            }

            let candidate = select_tesouro_candidate(day_quotes, &def);
            active_title_key = candidate.map(|c| c.title_key.clone());
            if let Some(c) = candidate {
                if gross_cash > 0.0 && c.investor_buy_price > 0.0 {
                    gross_lots.push(TesouroLot {
                        quantity: gross_cash / c.investor_buy_price,
                        buy_date: dt,
                        buy_price: c.investor_buy_price,
                    });
                    gross_cash = 0.0;
                }
                if net_cash > 0.0 && c.investor_buy_price > 0.0 {
                    net_lots.push(TesouroLot {
                        quantity: net_cash / c.investor_buy_price,
                        buy_date: dt,
                        buy_price: c.investor_buy_price,
                    });
                    net_cash = 0.0;
                }
            }
            current_quote = resolve(&active_title_key);
        } else if flow > 0.0 {
            if let Some(q) = current_quote {
                if gross_cash > 0.0 && q.investor_buy_price > 0.0 {
                    gross_lots.push(TesouroLot {
                        quantity: gross_cash / q.investor_buy_price,
                        buy_date: dt,
                        buy_price: q.investor_buy_price,
                    });
                    gross_cash = 0.0;
                }
                if net_cash > 0.0 && q.investor_buy_price > 0.0 {
                    net_lots.push(TesouroLot {
                        quantity: net_cash / q.investor_buy_price,
                        buy_date: dt,
                        buy_price: q.investor_buy_price,
                    });
                    net_cash = 0.0;
                }
            }
        }

        let (gross_equity, net_equity, est_exit_taxes) = match current_quote {
            None => (gross_cash, net_cash, 0.0),
            Some(q) => {
                let sell_price = if q.investor_sell_price.is_finite() {
                    q.investor_sell_price
                } else {
                    q.base_price
                };
                let gross_mv: f64 = gross_lots.iter().map(|l| l.quantity * sell_price).sum();
                let net_mv: f64 = net_lots.iter().map(|l| l.quantity * sell_price).sum();
                let est_tax: f64 = net_lots
                    .iter()
                    .map(|l| {
                        let days = (dt - l.buy_date).num_days().max(1) as u32;
                        fixed_income_exit_taxes(
                            l.quantity * l.buy_price,
                            l.quantity * sell_price,
                            days,
                        )
                    })
                    .sum();
                (gross_cash + gross_mv, net_cash + net_mv - est_tax, est_tax)
            }
        };

        last_estimated_exit_taxes = est_exit_taxes;
        gross_equity_values.push(gross_equity);
        net_equity_values.push(net_equity);
        flow_values.push(flow);
    }

    Ok(TesouroRollingSimulation {
        dates,
        gross_equity: gross_equity_values,
        flow_curve: flow_values,
        net_equity: net_equity_values,
        metadata: TesouroRollingMetadata {
            study_id: "retail_treasury".to_string(),
            title_type: def.title_type,
            family_id: def.family_id,
            family_label: def.family_label,
            target_duration_years: def.target_duration_years,
            selection_rule: def.selection_rule,
            roll_count,
            cash_drag_note: "Quando um titulo deixa de ser ofertado e nao ha substituto imediato, o caixa fica parado ate surgir um papel compativel.".to_string(),
            tax_model: "IR regressivo + IOF inferior a 30 dias".to_string(),
            realized_taxes,
            estimated_exit_taxes: last_estimated_exit_taxes,
            total_taxes: realized_taxes + last_estimated_exit_taxes,
        },
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CouponBondRequest {
    pub bond_type: String,
    pub principal_amount: f64,
    pub annual_coupon_rate: f64,
    pub years: u32,
    pub annual_inflation_rate: f64,
    pub reinvest: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CouponSemesterRow {
    pub semester_index: u32,
    pub holding_days: u32,
    pub updated_principal_vna: f64,
    pub gross_coupon: f64,
    pub tax_rate_pct: f64,
    pub tax_withheld: f64,
    pub net_coupon: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CouponBondSchedule {
    pub bond_type: String,
    pub principal_initial: f64,
    pub principal_final_vna: f64,
    pub total_semesters: u32,
    pub total_gross_coupons: f64,
    pub total_tax_withheld: f64,
    pub total_net_coupons: f64,
    pub effective_tax_rate_pct: f64,
    pub schedule: Vec<CouponSemesterRow>,
    pub tax_note: String,
}

fn round_decimals(v: f64, d: u32) -> f64 {
    let f = 10_f64.powi(d as i32);
    (v * f).round() / f
}

/// Calculate semiannual coupon payment schedule and regressive IR withholding for NTN-B / NTN-F.
pub fn calculate_coupon_bond_cash_flows(req: &CouponBondRequest) -> CouponBondSchedule {
    let upper = req.bond_type.to_uppercase();
    let is_ntnb = upper.contains("NTN-B") || upper.contains("IPCA");
    let total_semesters = (req.years * 2).max(1);
    let semiannual_coupon_rate = (1.0 + req.annual_coupon_rate).powf(0.5) - 1.0;
    let semiannual_inflation_rate = if is_ntnb {
        (1.0 + req.annual_inflation_rate).powf(0.5) - 1.0
    } else {
        0.0
    };

    let mut current_vna = req.principal_amount;
    let mut schedule = Vec::with_capacity(total_semesters as usize);
    let mut total_gross = 0.0;
    let mut total_net = 0.0;
    let mut total_tax = 0.0;

    for s in 1..=total_semesters {
        let holding_days = s * 180;
        let tax_rate = fixed_income_ir_rate(holding_days);
        if is_ntnb {
            current_vna *= 1.0 + semiannual_inflation_rate;
        }
        let gross_coupon = current_vna * semiannual_coupon_rate;
        let tax_amount = gross_coupon * tax_rate;
        let net_coupon = gross_coupon - tax_amount;

        total_gross += gross_coupon;
        total_tax += tax_amount;
        total_net += net_coupon;

        schedule.push(CouponSemesterRow {
            semester_index: s,
            holding_days,
            updated_principal_vna: round_decimals(current_vna, 2),
            gross_coupon: round_decimals(gross_coupon, 2),
            tax_rate_pct: round_decimals(tax_rate * 100.0, 1),
            tax_withheld: round_decimals(tax_amount, 2),
            net_coupon: round_decimals(net_coupon, 2),
        });
    }

    let effective_tax_rate_pct = if total_gross > 0.0 {
        round_decimals((total_tax / total_gross) * 100.0, 2)
    } else {
        0.0
    };

    CouponBondSchedule {
        bond_type: req.bond_type.clone(),
        principal_initial: round_decimals(req.principal_amount, 2),
        principal_final_vna: round_decimals(current_vna, 2),
        total_semesters,
        total_gross_coupons: round_decimals(total_gross, 2),
        total_tax_withheld: round_decimals(total_tax, 2),
        total_net_coupons: round_decimals(total_net, 2),
        effective_tax_rate_pct,
        schedule,
        tax_note: "Cupons semestrais de NTN-B e NTN-F sofrem retencao de IR na fonte conforme tabela regressiva (22.5% a 15%), reduzindo a eficiencia de reinvestimento.".to_string(),
    }
}

// ---------------------------------------------------------------------------
// 4. FII Exempt Dividend Cash Flows
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FiiDividendRequest {
    pub ticker: String,
    pub label: String,
    pub initial_capital: f64,
    pub share_price: f64,
    pub months: u32,
    pub monthly_dividend_yield: f64,
    pub reinvest: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FiiDividendMonth {
    pub month_index: u32,
    pub shares_held: f64,
    pub dividend_per_share: f64,
    pub gross_dividend: f64,
    pub net_dividend: f64,
    pub income_tax: f64,
    pub reinvested_shares: f64,
    pub closing_shares: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FiiDividendStream {
    pub ticker: String,
    pub label: String,
    pub reinvest_dividends: bool,
    pub initial_shares: f64,
    pub final_shares: f64,
    pub total_net_dividends: f64,
    pub total_tax_saved: f64,
    pub current_yield_on_cost_pct: f64,
    pub average_monthly_dividend: f64,
    pub monthly_schedule: Vec<FiiDividendMonth>,
    pub tax_note: String,
}

/// Calculate month-by-month tax-exempt dividend cash flows and reinvestment compounding for a FII.
pub fn calculate_fii_dividend_cash_flows(req: &FiiDividendRequest) -> FiiDividendStream {
    let clean_ticker = req.ticker.trim().to_uppercase();
    let price = req.share_price.max(1.0);
    let initial_shares = (req.initial_capital / price).max(1.0);
    let mut current_shares = initial_shares;
    let mut total_net = 0.0;
    let mut total_tax_saved = 0.0;
    let months = req.months.max(1);
    let mut monthly_schedule = Vec::with_capacity(months as usize);
    let dpa = price * req.monthly_dividend_yield;

    for m in 1..=months {
        let gross_div = current_shares * dpa;
        let net_div = gross_div;
        let tax_saved = gross_div * 0.15;
        total_tax_saved += tax_saved;
        total_net += net_div;

        let (new_shares, closing_shares) = if req.reinvest {
            let ns = net_div / price;
            (ns, current_shares + ns)
        } else {
            (0.0, current_shares)
        };

        monthly_schedule.push(FiiDividendMonth {
            month_index: m,
            shares_held: round_decimals(current_shares, 4),
            dividend_per_share: round_decimals(dpa, 4),
            gross_dividend: round_decimals(gross_div, 2),
            net_dividend: round_decimals(net_div, 2),
            income_tax: 0.0,
            reinvested_shares: round_decimals(new_shares, 4),
            closing_shares: round_decimals(closing_shares, 4),
        });
        current_shares = closing_shares;
    }

    let final_monthly_div = current_shares * dpa;
    let yield_on_cost = if req.initial_capital > 0.0 {
        (final_monthly_div * 12.0 / req.initial_capital) * 100.0
    } else {
        0.0
    };

    FiiDividendStream {
        ticker: clean_ticker,
        label: req.label.clone(),
        reinvest_dividends: req.reinvest,
        initial_shares: round_decimals(initial_shares, 4),
        final_shares: round_decimals(current_shares, 4),
        total_net_dividends: round_decimals(total_net, 2),
        total_tax_saved: round_decimals(total_tax_saved, 2),
        current_yield_on_cost_pct: round_decimals(yield_on_cost, 2),
        average_monthly_dividend: round_decimals(total_net / months as f64, 2),
        monthly_schedule,
        tax_note: "Rendimentos mensais de FIIs sao isentos de Imposto de Renda para pessoa fisica conforme Lei 11.033/2004, desde que negociados em bolsa e com >= 100 cotistas.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mtm_stress_positive_rate_shock_hurts_long_ipca_more_than_selic() {
        let ipca = simulate_mtm_stress(&MtmStressRequest {
            bond_kind: MtmBondKind::TesouroIpcaPlus,
            invested_amount: 100_000.0,
            purchase_annual_rate: 0.065,
            years_to_maturity: 10.0,
            holding_days: 180,
            shocks_bps: vec![-100, 0, 100],
        });
        let selic = simulate_mtm_stress(&MtmStressRequest {
            bond_kind: MtmBondKind::TesouroSelic,
            invested_amount: 100_000.0,
            purchase_annual_rate: 0.105,
            years_to_maturity: 5.0,
            holding_days: 180,
            shocks_bps: vec![-100, 0, 100],
        });
        let ipca_up = ipca.scenarios.iter().find(|s| s.shock_bps == 100).unwrap();
        let selic_up = selic.scenarios.iter().find(|s| s.shock_bps == 100).unwrap();
        assert!(ipca_up.exact_price_change_pct < -8.0);
        assert!(selic_up.exact_price_change_pct.abs() < 0.2);
    }

    #[test]
    fn gross_up_equivalence_interactive_calculates_higher_cdb_than_lci() {
        let res = calculate_gross_up_equivalence(&InteractiveGrossUpRequest {
            reference_cdi_annual_rate: 0.105,
            holding_days: 720,
            tax_exempt_pct_cdi: 0.85,
            tax_exempt_product: "LCI/LCA".into(),
            di_fund_admin_fee_annual: 0.005,
            tesouro_selic_pct_cdi: 0.98,
        });
        assert!(res.equivalence.equivalent_cdb_pct_cdi > 1.0);
        assert_eq!(res.comparable_taxable_products.len(), 4);
    }
}

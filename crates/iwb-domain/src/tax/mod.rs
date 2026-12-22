use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaxJurisdiction {
    Br,
    Us,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaxRegime {
    BrRegressiveFixedIncome,
    BrEquitiesSwing,
    BrEquitiesDayTrade,
    BrExempt,
    BrCrypto,
    CustomFlat,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TaxBracket {
    pub max_days: Option<u32>,
    pub rate_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TaxCalculationRequest {
    pub jurisdiction: TaxJurisdiction,
    pub regime: TaxRegime,
    pub gross_gain: f64,
    pub holding_days: u32,
    pub iof_applicable: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct TaxCalculationResult {
    pub ir_amount: f64,
    pub iof_amount: f64,
    pub total_tax: f64,
    pub effective_rate_pct: f64,
    pub net_gain: f64,
}

/// Regressive IOF table for the first 29 calendar days (index 1..=29).
pub const IOF_REGRESSIVE_RATES: [(u32, f64); 29] = [
    (1, 0.96),
    (2, 0.93),
    (3, 0.90),
    (4, 0.86),
    (5, 0.83),
    (6, 0.80),
    (7, 0.76),
    (8, 0.73),
    (9, 0.70),
    (10, 0.66),
    (11, 0.63),
    (12, 0.60),
    (13, 0.56),
    (14, 0.53),
    (15, 0.50),
    (16, 0.46),
    (17, 0.43),
    (18, 0.40),
    (19, 0.36),
    (20, 0.33),
    (21, 0.30),
    (22, 0.26),
    (23, 0.23),
    (24, 0.20),
    (25, 0.16),
    (26, 0.13),
    (27, 0.10),
    (28, 0.06),
    (29, 0.03),
];

/// Return the Brazilian regressive fixed-income IR rate (decimal, 0.225..=0.15).
pub fn fixed_income_ir_rate(holding_days: u32) -> f64 {
    if holding_days <= 180 {
        0.225
    } else if holding_days <= 360 {
        0.20
    } else if holding_days <= 720 {
        0.175
    } else {
        0.15
    }
}

/// Return the Brazilian IOF rate (decimal) for redemptions below 30 calendar days.
pub fn fixed_income_iof_rate(holding_days: u32) -> f64 {
    if (1..30).contains(&holding_days) {
        IOF_REGRESSIVE_RATES[(holding_days - 1) as usize].1
    } else {
        0.0
    }
}

/// Estimate total IR + IOF on fixed-income gains for one liquidation event.
pub fn fixed_income_exit_taxes(cost_basis: f64, sale_value: f64, holding_days: u32) -> f64 {
    let gross_gain = (sale_value - cost_basis).max(0.0);
    if gross_gain <= 0.0 {
        return 0.0;
    }
    let iof_tax = gross_gain * fixed_income_iof_rate(holding_days);
    let ir_tax = (gross_gain - iof_tax).max(0.0) * fixed_income_ir_rate(holding_days);
    iof_tax + ir_tax
}

/// Calculate single-event tax from a generic `TaxCalculationRequest`.
pub fn calculate_tax(req: &TaxCalculationRequest) -> TaxCalculationResult {
    let gain = req.gross_gain.max(0.0);
    if gain <= 0.0 {
        return TaxCalculationResult {
            ir_amount: 0.0,
            iof_amount: 0.0,
            total_tax: 0.0,
            effective_rate_pct: 0.0,
            net_gain: 0.0,
        };
    }

    let iof_rate = if req.iof_applicable && req.regime == TaxRegime::BrRegressiveFixedIncome {
        fixed_income_iof_rate(req.holding_days)
    } else {
        0.0
    };
    let iof_amount = gain * iof_rate;
    let taxable_after_iof = (gain - iof_amount).max(0.0);

    let ir_rate = match req.regime {
        TaxRegime::BrRegressiveFixedIncome => fixed_income_ir_rate(req.holding_days),
        TaxRegime::BrEquitiesSwing | TaxRegime::BrCrypto | TaxRegime::CustomFlat => 0.15,
        TaxRegime::BrEquitiesDayTrade => 0.20,
        TaxRegime::BrExempt => 0.0,
    };
    let ir_amount = taxable_after_iof * ir_rate;
    let total_tax = iof_amount + ir_amount;
    let effective_rate_pct = (total_tax / gain) * 100.0;

    TaxCalculationResult {
        ir_amount,
        iof_amount,
        total_tax,
        effective_rate_pct,
        net_gain: gain - total_tax,
    }
}

/// One asset holding for Brazilian multi-asset portfolio liquidation tax simulation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AssetTaxHolding {
    pub instrument_id: String,
    pub label: String,
    /// `"stocks"`, `"fiis"`, `"fixed_income_taxable"`, `"fixed_income_exempt"`,
    /// `"fund_multimarket"`, `"fund_equity"`, etc.
    pub asset_class: String,
    pub cost_basis: f64,
    pub current_value: f64,
    pub holding_days: u32,
}

/// Per-asset liquidation tax breakdown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AssetLiquidationTaxResult {
    pub instrument_id: String,
    pub label: String,
    pub asset_class: String,
    pub cost_basis: f64,
    pub sale_value: f64,
    pub capital_gain: f64,
    pub taxable_gain: f64,
    pub tax_rate_pct: f64,
    pub iof_rate_pct: f64,
    pub iof_amount: f64,
    pub tax_due: f64,
    pub net_proceeds: f64,
    pub is_exempt: bool,
    pub exemption_rule: Option<String>,
}

/// Aggregated Brazilian liquidation tax report for a multi-asset portfolio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PortfolioLiquidationTaxReport {
    pub total_cost_basis: f64,
    pub total_sale_value: f64,
    pub total_gross_profit: f64,
    pub total_taxable_gain: f64,
    pub total_tax_due: f64,
    pub total_iof_due: f64,
    pub total_net_proceeds: f64,
    pub effective_tax_rate_pct: f64,
    pub stock_monthly_sales_total: f64,
    pub stock_exemption_applied: bool,
    pub assets: Vec<AssetLiquidationTaxResult>,
    pub methodology: String,
}

fn round_decimals(value: f64, decimals: u32) -> f64 {
    let factor = 10_f64.powi(decimals as i32);
    (value * factor).round() / factor
}

/// Calculate exact Brazilian income tax on liquidation of a multi-asset portfolio.
pub fn simulate_portfolio_liquidation_tax(
    holdings: &[AssetTaxHolding],
    other_monthly_stock_sales: f64,
) -> PortfolioLiquidationTaxReport {
    let total_stock_sales: f64 = holdings
        .iter()
        .filter(|h| h.asset_class == "stocks")
        .map(|h| h.current_value)
        .sum::<f64>()
        + other_monthly_stock_sales;
    let stock_exemption_applies = total_stock_sales <= 20_000.0;

    let mut asset_results = Vec::with_capacity(holdings.len());
    let mut total_cost = 0.0;
    let mut total_sale = 0.0;
    let mut total_profit = 0.0;
    let mut total_taxable = 0.0;
    let mut total_tax = 0.0;
    let mut total_iof = 0.0;
    let mut total_net = 0.0;

    for h in holdings {
        let cost = h.cost_basis.max(0.0);
        let sale = h.current_value.max(0.0);
        let days = h.holding_days.max(1);
        let gain = (sale - cost).max(0.0);
        let asset_class = h.asset_class.as_str();

        let tax_rate;
        let mut iof_rate = 0.0;
        let mut is_exempt = false;
        let mut exemption_rule: Option<String> = None;

        match asset_class {
            "stocks" => {
                if stock_exemption_applies {
                    is_exempt = true;
                    exemption_rule = Some(
                        "Isencao de IR para vendas mensais de acoes <= R$ 20.000 (Lei 9.250/95)"
                            .to_string(),
                    );
                    tax_rate = 0.0;
                } else {
                    tax_rate = 0.15;
                }
            }
            "fiis" => {
                tax_rate = 0.20;
            }
            "fixed_income_exempt" => {
                is_exempt = true;
                exemption_rule = Some(
                    "Isencao de IR para LCI/LCA/CRI/CRA/Debentures (Lei 11.033/04 e 12.431/11)"
                        .to_string(),
                );
                tax_rate = 0.0;
            }
            "fixed_income_taxable" | "fund_multimarket" => {
                tax_rate = fixed_income_ir_rate(days);
                if days < 30 {
                    iof_rate = fixed_income_iof_rate(days);
                }
            }
            "fund_equity" => {
                tax_rate = 0.15;
            }
            _ => {
                tax_rate = 0.15;
            }
        }

        let iof_amount = gain * iof_rate;
        let taxable_gain = if is_exempt {
            0.0
        } else {
            (gain - iof_amount).max(0.0)
        };
        let tax_due = taxable_gain * tax_rate;
        let net_proceeds = sale - iof_amount - tax_due;

        total_cost += cost;
        total_sale += sale;
        total_profit += gain;
        total_taxable += taxable_gain;
        total_tax += tax_due;
        total_iof += iof_amount;
        total_net += net_proceeds;

        asset_results.push(AssetLiquidationTaxResult {
            instrument_id: h.instrument_id.clone(),
            label: h.label.clone(),
            asset_class: h.asset_class.clone(),
            cost_basis: round_decimals(cost, 2),
            sale_value: round_decimals(sale, 2),
            capital_gain: round_decimals(gain, 2),
            taxable_gain: round_decimals(taxable_gain, 2),
            tax_rate_pct: round_decimals(tax_rate * 100.0, 1),
            iof_rate_pct: round_decimals(iof_rate * 100.0, 1),
            iof_amount: round_decimals(iof_amount, 2),
            tax_due: round_decimals(tax_due, 2),
            net_proceeds: round_decimals(net_proceeds, 2),
            is_exempt,
            exemption_rule,
        });
    }

    let effective_rate = if total_profit > 0.0 {
        (total_tax / total_profit) * 100.0
    } else {
        0.0
    };

    PortfolioLiquidationTaxReport {
        total_cost_basis: round_decimals(total_cost, 2),
        total_sale_value: round_decimals(total_sale, 2),
        total_gross_profit: round_decimals(total_profit, 2),
        total_taxable_gain: round_decimals(total_taxable, 2),
        total_tax_due: round_decimals(total_tax, 2),
        total_iof_due: round_decimals(total_iof, 2),
        total_net_proceeds: round_decimals(total_net, 2),
        effective_tax_rate_pct: round_decimals(effective_rate, 2),
        stock_monthly_sales_total: round_decimals(total_stock_sales, 2),
        stock_exemption_applied: stock_exemption_applies,
        assets: asset_results,
        methodology: "Simula tributacao brasileira por classe de ativo: tabela regressiva (22.5% a 15%) e IOF para renda fixa comum; isencao para LCI/LCA; isencao de R$ 20k/mes para acoes; e 20% sobre ganho de capital em FIIs.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stocks_under_20k_are_exempt_and_over_20k_pay_15pct() {
        let exempt = simulate_portfolio_liquidation_tax(
            &[AssetTaxHolding {
                instrument_id: "petr4".into(),
                label: "PETR4".into(),
                asset_class: "stocks".into(),
                cost_basis: 10_000.0,
                current_value: 15_000.0,
                holding_days: 100,
            }],
            0.0,
        );
        assert!(exempt.stock_exemption_applied);
        assert_eq!(exempt.total_tax_due, 0.0);
        assert_eq!(exempt.total_net_proceeds, 15_000.0);

        let taxable = simulate_portfolio_liquidation_tax(
            &[AssetTaxHolding {
                instrument_id: "vale3".into(),
                label: "VALE3".into(),
                asset_class: "stocks".into(),
                cost_basis: 15_000.0,
                current_value: 25_000.0,
                holding_days: 100,
            }],
            0.0,
        );
        assert!(!taxable.stock_exemption_applied);
        assert_eq!(taxable.total_tax_due, 1_500.0);
        assert_eq!(taxable.total_net_proceeds, 23_500.0);
    }

    #[test]
    fn fixed_income_15d_applies_iof_then_ir() {
        let report = simulate_portfolio_liquidation_tax(
            &[AssetTaxHolding {
                instrument_id: "cdb_short".into(),
                label: "CDB 15 dias".into(),
                asset_class: "fixed_income_taxable".into(),
                cost_basis: 10_000.0,
                current_value: 10_100.0,
                holding_days: 15,
            }],
            0.0,
        );
        assert_eq!(report.total_iof_due, 50.0);
        assert_eq!(report.total_tax_due, 11.25);
        assert_eq!(report.total_net_proceeds, 10_038.75);
    }
}

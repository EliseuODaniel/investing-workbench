use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::montecarlo::{
    run_retirement_monte_carlo, RetirementMonteCarloRequest, RetirementMonteCarloResult,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RebalanceFrequency {
    Never,
    Monthly,
    Quarterly,
    Semiannual,
    Annual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PortfolioComponent {
    pub asset_id: String,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CustomPortfolioSpec {
    pub portfolio_id: String,
    pub name: String,
    pub components: Vec<PortfolioComponent>,
    pub rebalance: RebalanceFrequency,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PortfolioMetrics {
    pub total_return_pct: f64,
    pub cagr_pct: f64,
    pub volatility_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe_ratio: Option<f64>,
    pub sortino_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PortfolioSnapshot {
    pub portfolio_id: String,
    pub name: String,
    pub as_of: DateTime<Utc>,
    pub total_value: f64,
    pub components: Vec<PortfolioComponent>,
}

// ---------------------------------------------------------------------------
// 1. Smart Contributions (Buy-Only Water-Filling Rebalancing Optimizer)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SmartContributionComponent {
    pub sleeve_id: String,
    pub label: String,
    pub weight: f64,
    pub final_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SmartContributionInput {
    pub instrument_id: String,
    pub label: String,
    #[serde(default)]
    pub source_kind: Option<String>,
    pub final_value: f64,
    #[serde(default)]
    pub component_breakdown: Vec<SmartContributionComponent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct AssetRebalanceItem {
    pub instrument_id: String,
    pub label: String,
    pub target_weight_pct: f64,
    pub current_balance: f64,
    pub current_weight_pct: f64,
    pub suggested_contribution: f64,
    pub suggested_contribution_pct: f64,
    pub projected_balance: f64,
    pub projected_weight_pct: f64,
    pub weight_gap_before_pct: f64,
    pub weight_gap_after_pct: f64,
    pub rebalance_status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SmartContributionPlan {
    pub title: String,
    pub description: String,
    pub contribution_amount: f64,
    pub current_total_balance: f64,
    pub projected_total_balance: f64,
    pub allocations: Vec<AssetRebalanceItem>,
    pub unallocated_amount: f64,
    pub efficiency_score_pct: f64,
    pub methodology: String,
}

struct WaterFillAsset {
    instrument_id: String,
    label: String,
    target_weight: f64,
    current_balance: f64,
}

fn round_decimals(v: f64, d: u32) -> f64 {
    let f = 10_f64.powi(d as i32);
    (v * f).round() / f
}

/// Build a buy-only water-filling rebalancing contribution plan.
pub fn build_smart_contributions_plan(
    results: &[SmartContributionInput],
    contribution_amount: f64,
) -> Option<SmartContributionPlan> {
    if results.is_empty() {
        return None;
    }

    let portfolio_rows: Vec<&SmartContributionInput> = results
        .iter()
        .filter(|r| {
            !r.component_breakdown.is_empty()
                || r.source_kind.as_deref() == Some("custom_portfolio")
        })
        .collect();

    let mut assets: Vec<WaterFillAsset> = Vec::new();
    if let Some(best_portfolio) = portfolio_rows
        .iter()
        .copied()
        .max_by(|a, b| a.final_value.total_cmp(&b.final_value))
    {
        if best_portfolio.component_breakdown.len() >= 2 {
            for comp in &best_portfolio.component_breakdown {
                assets.push(WaterFillAsset {
                    instrument_id: comp.sleeve_id.clone(),
                    label: comp.label.clone(),
                    target_weight: comp.weight,
                    current_balance: comp.final_value,
                });
            }
        }
    }

    if assets.is_empty() {
        let equal_weight = 1.0 / results.len() as f64;
        for row in results {
            assets.push(WaterFillAsset {
                instrument_id: row.instrument_id.clone(),
                label: row.label.clone(),
                target_weight: equal_weight,
                current_balance: row.final_value,
            });
        }
    }

    if assets.len() < 2 {
        return None;
    }

    let total_target_weight: f64 = assets.iter().map(|a| a.target_weight).sum();
    if total_target_weight <= 0.0 {
        let eq = 1.0 / assets.len() as f64;
        for a in &mut assets {
            a.target_weight = eq;
        }
    } else {
        for a in &mut assets {
            a.target_weight /= total_target_weight;
        }
    }

    let contribution = if contribution_amount > 0.0 {
        contribution_amount
    } else {
        1_000.0
    };
    let current_total: f64 = assets.iter().map(|a| a.current_balance).sum();

    if current_total <= 0.0 {
        let allocations = assets
            .iter()
            .map(|a| {
                let contrib = round_decimals(contribution * a.target_weight, 2);
                let pct = round_decimals(a.target_weight * 100.0, 2);
                AssetRebalanceItem {
                    instrument_id: a.instrument_id.clone(),
                    label: a.label.clone(),
                    target_weight_pct: pct,
                    current_balance: 0.0,
                    current_weight_pct: pct,
                    suggested_contribution: contrib,
                    suggested_contribution_pct: pct,
                    projected_balance: contrib,
                    projected_weight_pct: pct,
                    weight_gap_before_pct: 0.0,
                    weight_gap_after_pct: 0.0,
                    rebalance_status: "balanced".to_string(),
                }
            })
            .collect();
        return Some(SmartContributionPlan {
            title: "Aporte inteligente de rebalanceamento".to_string(),
            description: "Calcula a distribuicao otimizada do proximo aporte para aproximar a carteira dos pesos-alvo sem gerar vendas ou eventos tributaveis.".to_string(),
            contribution_amount: round_decimals(contribution, 2),
            current_total_balance: 0.0,
            projected_total_balance: round_decimals(contribution, 2),
            allocations,
            unallocated_amount: 0.0,
            efficiency_score_pct: 100.0,
            methodology: "Algoritmo de water-filling que direciona o fluxo de caixa exclusivamente para os ativos mais abaixo do peso-alvo, reduzindo desvios sem custos de venda.".to_string(),
        });
    }

    let projected_total = current_total + contribution;
    let mut low = assets
        .iter()
        .map(|a| a.current_balance / a.target_weight.max(1e-6))
        .fold(f64::INFINITY, f64::min);
    let mut high = (current_total + contribution) * 2.0;

    for _ in 0..50 {
        let mid = (low + high) / 2.0;
        let sum_contrib: f64 = assets
            .iter()
            .map(|a| (mid * a.target_weight - a.current_balance).max(0.0))
            .sum();
        if sum_contrib < contribution {
            low = mid;
        } else {
            high = mid;
        }
    }

    let optimal_lambda = (low + high) / 2.0;
    let raw_contributions: Vec<f64> = assets
        .iter()
        .map(|a| (optimal_lambda * a.target_weight - a.current_balance).max(0.0))
        .collect();
    let sum_raw: f64 = raw_contributions.iter().sum();

    let mut scaled_contributions: Vec<f64> = if sum_raw > 0.0 {
        raw_contributions
            .iter()
            .map(|&c| round_decimals((c / sum_raw) * contribution, 2))
            .collect()
    } else {
        assets
            .iter()
            .map(|a| round_decimals(contribution * a.target_weight, 2))
            .collect()
    };

    let drift = contribution - scaled_contributions.iter().sum::<f64>();
    if drift.abs() > 0.0 && !scaled_contributions.is_empty() {
        let max_idx = scaled_contributions
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(idx, _)| idx)
            .unwrap_or(0);
        scaled_contributions[max_idx] = round_decimals(scaled_contributions[max_idx] + drift, 2);
    }

    let mut allocations = Vec::with_capacity(assets.len());
    let mut initial_sq_error = 0.0;
    let mut final_sq_error = 0.0;

    for (i, a) in assets.iter().enumerate() {
        let c_bal = a.current_balance;
        let t_wt = a.target_weight;
        let s_contrib = scaled_contributions[i];
        let p_bal = c_bal + s_contrib;

        let c_wt = if current_total > 0.0 {
            c_bal / current_total
        } else {
            t_wt
        };
        let p_wt = if projected_total > 0.0 {
            p_bal / projected_total
        } else {
            t_wt
        };

        let gap_before = (c_wt - t_wt) * 100.0;
        let gap_after = (p_wt - t_wt) * 100.0;
        initial_sq_error += gap_before * gap_before;
        final_sq_error += gap_after * gap_after;

        let status = if gap_before < -0.5 && s_contrib > 0.0 {
            "underweight_receiving"
        } else if gap_before > 0.5 {
            "overweight_hold"
        } else {
            "balanced"
        };

        allocations.push(AssetRebalanceItem {
            instrument_id: a.instrument_id.clone(),
            label: a.label.clone(),
            target_weight_pct: round_decimals(t_wt * 100.0, 2),
            current_balance: round_decimals(c_bal, 2),
            current_weight_pct: round_decimals(c_wt * 100.0, 2),
            suggested_contribution: round_decimals(s_contrib, 2),
            suggested_contribution_pct: if contribution > 0.0 {
                round_decimals((s_contrib / contribution) * 100.0, 2)
            } else {
                0.0
            },
            projected_balance: round_decimals(p_bal, 2),
            projected_weight_pct: round_decimals(p_wt * 100.0, 2),
            weight_gap_before_pct: round_decimals(gap_before, 2),
            weight_gap_after_pct: round_decimals(gap_after, 2),
            rebalance_status: status.to_string(),
        });
    }

    let efficiency = if initial_sq_error > 0.0 {
        ((1.0 - (final_sq_error / initial_sq_error)) * 100.0).clamp(0.0, 100.0)
    } else {
        100.0
    };

    Some(SmartContributionPlan {
        title: "Aporte inteligente de rebalanceamento".to_string(),
        description: "Calcula a distribuicao otimizada do proximo aporte para aproximar a carteira dos pesos-alvo sem gerar vendas ou eventos tributaveis.".to_string(),
        contribution_amount: round_decimals(contribution, 2),
        current_total_balance: round_decimals(current_total, 2),
        projected_total_balance: round_decimals(projected_total, 2),
        allocations,
        unallocated_amount: 0.0,
        efficiency_score_pct: round_decimals(efficiency, 1),
        methodology: "Algoritmo de water-filling que direciona o fluxo de caixa exclusivamente para os ativos mais abaixo do peso-alvo, reduzindo desvios sem custos de venda.".to_string(),
    })
}

// ---------------------------------------------------------------------------
// 2. Portfolio Lifecycle & Withdrawal Plan
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LifecycleRowInput {
    pub instrument_id: String,
    pub label: String,
    pub source_kind: Option<String>,
    pub final_value: f64,
    pub final_value_real_net: f64,
    pub max_drawdown: f64,
    pub real_cagr: f64,
    pub annual_volatility: f64,
    #[serde(default)]
    pub component_breakdown: Vec<SmartContributionComponent>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ScenarioCard {
    pub scenario_id: String,
    pub label: String,
    pub description: String,
    pub best_match_id: String,
    pub best_match_label: String,
    pub metric_label: String,
    pub metric_value: f64,
    pub metric_kind: String,
    pub target_value: Option<f64>,
    pub target_met: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WithdrawalCandidate {
    pub instrument_id: String,
    pub label: String,
    pub final_value_real_net: f64,
    pub monthly_withdrawal: f64,
    pub income_gap: Option<f64>,
    pub target_met: Option<bool>,
    pub max_drawdown: f64,
    pub real_cagr: f64,
    pub annual_volatility: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RetirementStressTest {
    pub scenario_id: String,
    pub label: String,
    pub description: String,
    pub withdrawal_multiplier: f64,
    pub drawdown_buffer: f64,
    pub stressed_monthly_withdrawal: f64,
    pub income_gap: Option<f64>,
    pub target_met: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WithdrawalPlan {
    pub title: String,
    pub withdrawal_rate: f64,
    pub monthly_income_target: Option<f64>,
    pub best_candidate_id: Option<String>,
    pub best_candidate_label: Option<String>,
    pub target_met_count: usize,
    pub feasibility_label: String,
    pub candidates: Vec<WithdrawalCandidate>,
    pub stress_tests: Vec<RetirementStressTest>,
    pub stochastic_monte_carlo: Option<RetirementMonteCarloResult>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PortfolioLifecycleScenarios {
    pub title: String,
    pub plain_language_summary: String,
    pub uses_portfolio_rows: bool,
    pub portfolio_count: usize,
    pub scenario_cards: Vec<ScenarioCard>,
    pub withdrawal_plan: WithdrawalPlan,
    pub smart_contributions: Option<SmartContributionPlan>,
}

pub fn build_portfolio_lifecycle_scenarios(
    rows: &[LifecycleRowInput],
    monthly_income_target: f64,
) -> Option<PortfolioLifecycleScenarios> {
    if rows.is_empty() {
        return None;
    }

    let portfolio_rows: Vec<&LifecycleRowInput> = rows
        .iter()
        .filter(|r| {
            !r.component_breakdown.is_empty()
                || r.source_kind.as_deref() == Some("custom_portfolio")
        })
        .collect();
    let candidates_src: Vec<&LifecycleRowInput> = if portfolio_rows.is_empty() {
        rows.iter().collect()
    } else {
        portfolio_rows.clone()
    };

    let best_income = candidates_src
        .iter()
        .copied()
        .max_by(|a, b| a.final_value_real_net.total_cmp(&b.final_value_real_net))?;
    let best_preservation = candidates_src
        .iter()
        .copied()
        .max_by(|a, b| a.max_drawdown.total_cmp(&b.max_drawdown))?;
    let best_accumulation = candidates_src
        .iter()
        .copied()
        .max_by(|a, b| a.final_value.total_cmp(&b.final_value))?;
    let best_real_return = candidates_src
        .iter()
        .copied()
        .max_by(|a, b| a.real_cagr.total_cmp(&b.real_cagr))?;

    let target_opt = if monthly_income_target > 0.0 {
        Some(monthly_income_target)
    } else {
        None
    };
    let target_capital = target_opt.map(|m| m * 12.0 / 0.04);

    let est_monthly = best_income.final_value_real_net * 0.04 / 12.0;
    let scenario_cards = vec![
        ScenarioCard {
            scenario_id: "real_monthly_withdrawal".into(),
            label: "Retirada mensal real estimada".into(),
            description: "Aproxima uma retirada mensal real usando 4% ao ano sobre o patrimonio real liquido final.".into(),
            best_match_id: best_income.instrument_id.clone(),
            best_match_label: best_income.label.clone(),
            metric_label: "Renda mensal real estimada".into(),
            metric_value: est_monthly,
            metric_kind: "currency".into(),
            target_value: target_opt,
            target_met: target_opt.map(|t| est_monthly >= t),
        },
        ScenarioCard {
            scenario_id: "retirement_target".into(),
            label: "Aposentadoria por alvo de renda".into(),
            description: "Compara o patrimonio real liquido final com o capital aproximado necessario para sustentar a renda mensal informada.".into(),
            best_match_id: best_real_return.instrument_id.clone(),
            best_match_label: best_real_return.label.clone(),
            metric_label: "Patrimonio real liquido".into(),
            metric_value: best_real_return.final_value_real_net,
            metric_kind: "currency".into(),
            target_value: target_capital,
            target_met: target_capital.map(|t| best_real_return.final_value_real_net >= t),
        },
        ScenarioCard {
            scenario_id: "pre_retirement_stability".into(),
            label: "Pre-aposentadoria e estabilidade".into(),
            description: "Prioriza a alternativa com menor queda historica entre as carteiras ou comparativos selecionados.".into(),
            best_match_id: best_preservation.instrument_id.clone(),
            best_match_label: best_preservation.label.clone(),
            metric_label: "Drawdown maximo".into(),
            metric_value: best_preservation.max_drawdown,
            metric_kind: "percent".into(),
            target_value: None,
            target_met: None,
        },
        ScenarioCard {
            scenario_id: "wealth_accumulation".into(),
            label: "Acumulacao de patrimonio".into(),
            description: "Mostra a linha que mais acumulou valor nominal com o mesmo fluxo de aportes.".into(),
            best_match_id: best_accumulation.instrument_id.clone(),
            best_match_label: best_accumulation.label.clone(),
            metric_label: "Valor final".into(),
            metric_value: best_accumulation.final_value,
            metric_kind: "currency".into(),
            target_value: None,
            target_met: None,
        },
    ];

    let mut ranked = candidates_src;
    ranked.sort_by(|a, b| b.final_value_real_net.total_cmp(&a.final_value_real_net));
    let candidates: Vec<WithdrawalCandidate> = ranked
        .into_iter()
        .take(5)
        .map(|row| {
            let monthly_withdrawal = row.final_value_real_net * 0.04 / 12.0;
            let income_gap = target_opt.map(|t| monthly_withdrawal - t);
            WithdrawalCandidate {
                instrument_id: row.instrument_id.clone(),
                label: row.label.clone(),
                final_value_real_net: row.final_value_real_net,
                monthly_withdrawal,
                income_gap,
                target_met: income_gap.map(|g| g >= 0.0),
                max_drawdown: row.max_drawdown,
                real_cagr: row.real_cagr,
                annual_volatility: row.annual_volatility,
            }
        })
        .collect();

    let best_cand = candidates.first();
    let target_met_count = candidates
        .iter()
        .filter(|c| c.target_met == Some(true))
        .count();

    let stress_tests = if let Some(bc) = best_cand {
        let hist_dd = bc.max_drawdown.min(0.0).abs();
        let specs = [
            ("base_rule", "Base historica", 1.0, 0.0, "Usa a retirada de 4% a.a. sobre o patrimonio real liquido final."),
            ("conservative_income", "Renda conservadora", 0.85, hist_dd * 0.25, "Reduz a renda para criar margem contra anos ruins e custos nao modelados."),
            ("sequence_stress", "Estresse de sequencia", 0.70, hist_dd * 0.50, "Aplica uma margem mais dura para simular aposentadoria iniciando perto de um periodo ruim."),
        ];
        specs
            .into_iter()
            .map(|(id, label, mult, buf, desc)| {
                let stressed = bc.monthly_withdrawal * mult * (1.0 - buf.min(0.50));
                let gap = target_opt.map(|t| stressed - t);
                RetirementStressTest {
                    scenario_id: id.into(),
                    label: label.into(),
                    description: desc.into(),
                    withdrawal_multiplier: mult,
                    drawdown_buffer: buf,
                    stressed_monthly_withdrawal: stressed,
                    income_gap: gap,
                    target_met: gap.map(|g| g >= 0.0),
                }
            })
            .collect()
    } else {
        Vec::new()
    };

    let stochastic_monte_carlo = best_cand.map(|bc| {
        let monthly_wd = target_opt.unwrap_or(bc.monthly_withdrawal);
        let monthly_base = (1.0 + bc.real_cagr.max(-0.95)).powf(1.0 / 12.0) - 1.0;
        let monthly_vol = bc.annual_volatility.max(0.0) / 12.0_f64.sqrt();
        run_retirement_monte_carlo(&RetirementMonteCarloRequest {
            capital: bc.final_value_real_net,
            monthly_withdrawal: monthly_wd,
            horizon_months: 360,
            monthly_base_return: monthly_base,
            monthly_volatility: monthly_vol,
            seed_label: bc.instrument_id.clone(),
            simulation_count: 5_000,
            degrees_of_freedom: 5.0,
        })
    });

    let feasibility_label = if monthly_income_target <= 0.0 {
        "Defina uma meta de renda mensal para medir o gap."
    } else if best_cand.and_then(|c| c.target_met) == Some(true) {
        "A melhor alternativa cobre a meta neste recorte historico."
    } else {
        "Nenhuma alternativa cobre a meta neste recorte historico."
    };

    let sc_inputs: Vec<SmartContributionInput> = rows
        .iter()
        .map(|r| SmartContributionInput {
            instrument_id: r.instrument_id.clone(),
            label: r.label.clone(),
            source_kind: r.source_kind.clone(),
            final_value: r.final_value,
            component_breakdown: r.component_breakdown.clone(),
        })
        .collect();
    let smart_contributions = build_smart_contributions_plan(
        &sc_inputs,
        if monthly_income_target > 0.0 {
            monthly_income_target
        } else {
            1_000.0
        },
    );

    Some(PortfolioLifecycleScenarios {
        title: "Cenarios completos de carteira".to_string(),
        plain_language_summary: "Traduz o comparativo em perguntas de vida financeira: retirada mensal, aposentadoria, pre-aposentadoria, acumulacao e diversificacao.".to_string(),
        uses_portfolio_rows: !portfolio_rows.is_empty(),
        portfolio_count: portfolio_rows.len(),
        scenario_cards,
        withdrawal_plan: WithdrawalPlan {
            title: "Plano didatico de retirada".to_string(),
            withdrawal_rate: 0.04,
            monthly_income_target: target_opt,
            best_candidate_id: best_cand.map(|c| c.instrument_id.clone()),
            best_candidate_label: best_cand.map(|c| c.label.clone()),
            target_met_count,
            feasibility_label: feasibility_label.to_string(),
            candidates,
            stress_tests,
            stochastic_monte_carlo,
        },
        smart_contributions,
    })
}

// ---------------------------------------------------------------------------
// 3. Executive Factsheet HTML Builder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FactsheetAssetRow {
    pub label: String,
    pub category_id: String,
    pub final_value: f64,
    pub cagr: f64,
    pub max_drawdown: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FactsheetRequest {
    pub study_title: String,
    pub objective: String,
    pub horizon: String,
    pub liquidity: String,
    pub final_value: f64,
    pub real_cagr: f64,
    pub max_drawdown: f64,
    pub sharpe_ratio: f64,
    pub rows: Vec<FactsheetAssetRow>,
    pub smart_contributions: Option<SmartContributionPlan>,
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Build a printable HTML executive factsheet (Lâmina Executiva de Carteira).
pub fn build_portfolio_factsheet_html(req: &FactsheetRequest) -> String {
    let mut rows_html = String::new();
    for item in &req.rows {
        rows_html.push_str(&format!(
            "<tr><td style='padding: 8px 12px; font-weight: 600;'>{}</td><td style='padding: 8px 12px; color: #64748b;'>{}</td><td style='padding: 8px 12px; text-align: right;'>R$ {:.2}</td><td style='padding: 8px 12px; text-align: right; color: #059669;'>{:.2}%</td><td style='padding: 8px 12px; text-align: right; color: #dc2626;'>{:.2}%</td></tr>\n",
            escape_html(&item.label),
            escape_html(&item.category_id),
            item.final_value,
            item.cagr * 100.0,
            item.max_drawdown * 100.0,
        ));
    }
    if rows_html.is_empty() {
        rows_html.push_str("<tr><td colspan='5' style='text-align: center; padding: 16px; color: #94a3b8;'>Nenhum ativo selecionado</td></tr>");
    }

    let mut smart_html = String::new();
    if let Some(sc) = &req.smart_contributions {
        if !sc.allocations.is_empty() {
            let mut smart_rows = String::new();
            for alloc in &sc.allocations {
                smart_rows.push_str(&format!(
                    "<tr><td style='padding: 6px 10px;'>{}</td><td style='padding: 6px 10px; text-align: right;'>{:.1}%</td><td style='padding: 6px 10px; text-align: right;'>{:.1}%</td><td style='padding: 6px 10px; text-align: right;'>R$ {:.2}</td><td style='padding: 6px 10px; text-align: center;'>{}</td></tr>\n",
                    escape_html(&alloc.label),
                    alloc.target_weight_pct,
                    alloc.current_weight_pct,
                    alloc.suggested_contribution,
                    escape_html(&alloc.rebalance_status),
                ));
            }
            smart_html = format!(
                "<div style='margin-top: 24px; padding: 16px; background: #f8fafc;'><h3 style='margin: 0 0 8px 0; font-size: 14px;'>Plano de Aporte Inteligente</h3><table style='width: 100%; border-collapse: collapse; font-size: 12px;'><thead><tr><th>Ativo</th><th>Meta</th><th>Atual</th><th>Aporte</th><th>Ação</th></tr></thead><tbody>{smart_rows}</tbody></table></div>"
            );
        }
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="pt-BR">
<head>
    <meta charset="UTF-8">
    <title>{title} - Factsheet</title>
    <style>
        body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Arial, sans-serif; margin: 0; padding: 32px; color: #0f172a; background-color: #ffffff; line-height: 1.5; }}
        .header {{ display: flex; justify-content: space-between; align-items: flex-start; border-bottom: 2px solid #0f172a; padding-bottom: 16px; margin-bottom: 24px; }}
        .metric-grid {{ display: grid; grid-template-columns: repeat(4, 1fr); gap: 16px; margin-bottom: 24px; }}
        .metric-card {{ padding: 14px; background-color: #f8fafc; border: 1px solid #e2e8f0; border-radius: 8px; }}
        table {{ width: 100%; border-collapse: collapse; font-size: 13px; }}
        th {{ background-color: #f1f5f9; color: #334155; font-weight: 600; padding: 10px 12px; border-bottom: 2px solid #cbd5e1; }}
    </style>
</head>
<body>
    <div class="header">
        <div>
            <div>SYSTEMS STUDIO / INVESTING WORKBENCH</div>
            <h1>{title}</h1>
        </div>
        <div>Perfil: {objective} · Horizonte: {horizon} · Liquidez: {liquidity}</div>
    </div>
    <div class="metric-grid">
        <div class="metric-card"><div>Valor Final Acumulado</div><div>R$ {final_val:.2}</div></div>
        <div class="metric-card"><div>CAGR Real Líquido</div><div>{real_cagr:.2}% a.a.</div></div>
        <div class="metric-card"><div>Drawdown Máximo</div><div>{max_dd:.2}%</div></div>
        <div class="metric-card"><div>Índice Sharpe</div><div>{sharpe:.2}</div></div>
    </div>
    <table>
        <thead><tr><th>Ativo / Componente</th><th>Classe</th><th>Valor Final</th><th>CAGR Nominal</th><th>Drawdown Máx</th></tr></thead>
        <tbody>{rows_html}</tbody>
    </table>
    {smart_html}
    <div class="footer"><strong>Aviso Legal &amp; Metodologia:</strong> Documento gerado automaticamente para fins didaticos. Rentabilidade passada nao garante resultados futuros.</div>
</body>
</html>"#,
        title = escape_html(&req.study_title),
        objective = escape_html(&req.objective),
        horizon = escape_html(&req.horizon),
        liquidity = escape_html(&req.liquidity),
        final_val = req.final_value,
        real_cagr = req.real_cagr * 100.0,
        max_dd = req.max_drawdown * 100.0,
        sharpe = req.sharpe_ratio,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_contributions_directs_entire_aporte_to_underweight_asset() {
        let plan = build_smart_contributions_plan(
            &[
                SmartContributionInput {
                    instrument_id: "asset_a".into(),
                    label: "Ativo A".into(),
                    source_kind: None,
                    final_value: 6_000.0,
                    component_breakdown: vec![],
                },
                SmartContributionInput {
                    instrument_id: "asset_b".into(),
                    label: "Ativo B".into(),
                    source_kind: None,
                    final_value: 2_000.0,
                    component_breakdown: vec![],
                },
            ],
            2_000.0,
        )
        .expect("plan");
        assert_eq!(plan.allocations[0].suggested_contribution, 0.0);
        assert_eq!(plan.allocations[1].suggested_contribution, 2_000.0);
    }

    #[test]
    fn factsheet_html_escapes_user_inputs() {
        let html = build_portfolio_factsheet_html(&FactsheetRequest {
            study_title: "Carteira <script>alert(1)</script>".into(),
            objective: "balanced".into(),
            horizon: "5 anos".into(),
            liquidity: "monthly".into(),
            final_value: 15_000.0,
            real_cagr: 0.08,
            max_drawdown: -0.12,
            sharpe_ratio: 1.1,
            rows: vec![],
            smart_contributions: None,
        });
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }
}

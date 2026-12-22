use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::engine::ComparisonResultRow;
use super::DecisionProfile;

// ---------------------------------------------------------------------------
// 1. Decision Profile Scoring & Normalization
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct NormalizedDecisionProfile {
    pub objective: String,
    pub objective_label: String,
    pub horizon_years: u16,
    pub liquidity_need: String,
    pub liquidity_need_label: String,
    pub mark_to_market_tolerance: String,
    pub mark_to_market_tolerance_label: String,
    pub tax_view: String,
    pub tax_view_label: String,
    pub monthly_income_target: f64,
}

pub fn normalize_decision_profile(profile: &DecisionProfile) -> NormalizedDecisionProfile {
    let objective = match profile.objective.trim().to_lowercase().as_str() {
        "reserve" => ("reserve", "Reserva e liquidez"),
        "real_return" => ("real_return", "Ganhar acima da inflacao"),
        "income" => ("income", "Gerar renda"),
        "growth" => ("growth", "Crescer patrimonio"),
        "retirement" => ("retirement", "Aposentadoria"),
        _ => ("balanced", "Equilibrar retorno e risco"),
    };
    let liquidity = match profile.liquidity_need.trim().to_lowercase().as_str() {
        "daily" => ("daily", "Posso precisar a qualquer momento"),
        "long_term" => ("long_term", "Nao preciso de liquidez no curto prazo"),
        _ => ("monthly", "Posso esperar algumas semanas"),
    };
    let mtm = match profile
        .mark_to_market_tolerance
        .trim()
        .to_lowercase()
        .as_str()
    {
        "low" => ("low", "Baixa"),
        "high" => ("high", "Alta"),
        _ => ("medium", "Media"),
    };
    let tax = match profile.tax_view.trim().to_lowercase().as_str() {
        "net" => ("net", "Liquida estimada"),
        "both" => ("both", "Bruta e liquida"),
        _ => ("gross", "Bruta"),
    };
    NormalizedDecisionProfile {
        objective: objective.0.into(),
        objective_label: objective.1.into(),
        horizon_years: profile.horizon_years.clamp(1, 40),
        liquidity_need: liquidity.0.into(),
        liquidity_need_label: liquidity.1.into(),
        mark_to_market_tolerance: mtm.0.into(),
        mark_to_market_tolerance_label: mtm.1.into(),
        tax_view: tax.0.into(),
        tax_view_label: tax.1.into(),
        monthly_income_target: profile.monthly_income_target.max(0.0),
    }
}

pub fn build_decision_profile_notes(profile: &NormalizedDecisionProfile) -> Vec<String> {
    let mut notes = vec![
        format!(
            "Objetivo informado: {} em um horizonte de {} ano(s).",
            profile.objective_label, profile.horizon_years
        ),
        format!("Liquidez: {}.", profile.liquidity_need_label),
        format!(
            "Tolerancia a marcacao a mercado: {}.",
            profile.mark_to_market_tolerance_label.to_lowercase()
        ),
        format!(
            "Leitura tributaria preferida: {}.",
            profile.tax_view_label.to_lowercase()
        ),
    ];
    if profile.monthly_income_target > 0.0 {
        notes.push(format!(
            "Meta de renda mensal informada: R$ {:.2} antes de ajustes finos.",
            profile.monthly_income_target
        ));
    }
    notes
}

/// Compute a 0..=1 profile fit score for one comparison row under a given objective.
pub fn score_profile_fit(row: &ComparisonResultRow, objective: &str) -> f64 {
    match objective.to_lowercase().as_str() {
        "income" | "income_cashflow" | "renda" => {
            (row.net_profit / row.invested_total.abs().max(1.0)).clamp(0.0, 1.0)
        }
        "reserve" | "retirement" => (1.0 + row.max_drawdown).clamp(0.0, 1.0),
        _ => row.real_cagr.clamp(0.0, 1.0),
    }
}

// ---------------------------------------------------------------------------
// 2. Rankings & Screeners
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RankingEntry {
    pub rank: usize,
    pub instrument_id: String,
    pub label: String,
    pub category_label: String,
    pub value: f64,
    pub secondary_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RankingTable {
    pub ranking_id: String,
    pub label: String,
    pub metric_label: String,
    pub metric_kind: String,
    pub rows: Vec<RankingEntry>,
}

fn build_ranking(
    id: &str,
    label: &str,
    metric_label: &str,
    metric_kind: &str,
    rows: &[ComparisonResultRow],
    extract: impl Fn(&ComparisonResultRow) -> f64,
    descending: bool,
) -> RankingTable {
    let mut items: Vec<(&ComparisonResultRow, f64)> =
        rows.iter().map(|r| (r, extract(r))).collect();
    items.sort_by(|a, b| {
        if descending {
            b.1.total_cmp(&a.1)
        } else {
            a.1.total_cmp(&b.1)
        }
    });
    RankingTable {
        ranking_id: id.into(),
        label: label.into(),
        metric_label: metric_label.into(),
        metric_kind: metric_kind.into(),
        rows: items
            .into_iter()
            .take(8)
            .enumerate()
            .map(|(idx, (r, v))| RankingEntry {
                rank: idx + 1,
                instrument_id: r.instrument_id.clone(),
                label: r.label.clone(),
                category_label: r.category_label.clone(),
                value: v,
                secondary_value: r.final_value_real_net,
            })
            .collect(),
    }
}

/// Build quantitative rankings (period return, real CAGR, drawdown, volatility, guided factor score).
pub fn build_market_rankings(
    rows: &[ComparisonResultRow],
    objective: &str,
) -> Vec<RankingTable> {
    if rows.is_empty() {
        return Vec::new();
    }
    let normalize = |extract: fn(&ComparisonResultRow) -> f64, higher_is_better: bool| -> Vec<f64> {
        let vals: Vec<f64> = rows.iter().map(extract).collect();
        let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if (max - min).abs() < 1e-12 {
            return vec![1.0; vals.len()];
        }
        vals.into_iter()
            .map(|v| {
                let s = (v - min) / (max - min);
                if higher_is_better { s } else { 1.0 - s }
            })
            .collect()
    };

    let real_s = normalize(|r| r.real_cagr, true);
    let period_s = normalize(|r| r.total_return_on_invested, true);
    let dd_s = normalize(|r| r.max_drawdown, true);
    let vol_s = normalize(|r| r.annual_volatility, false);
    let (w_real, w_per, w_dd, w_vol) = match objective.to_lowercase().as_str() {
        "reserve" | "preservation" => (0.25, 0.15, 0.35, 0.25),
        "growth" | "accumulation" => (0.40, 0.30, 0.15, 0.15),
        "income" | "retirement" => (0.35, 0.20, 0.25, 0.20),
        _ => (0.35, 0.25, 0.20, 0.20),
    };

    let mut factor_items: Vec<(&ComparisonResultRow, f64)> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            (
                r,
                w_real * real_s[i] + w_per * period_s[i] + w_dd * dd_s[i] + w_vol * vol_s[i],
            )
        })
        .collect();
    factor_items.sort_by(|a, b| b.1.total_cmp(&a.1));

    let factor_table = RankingTable {
        ranking_id: "guided_factor_score".into(),
        label: "Score fatorial guiado".into(),
        metric_label: "Score".into(),
        metric_kind: "percent".into(),
        rows: factor_items
            .into_iter()
            .take(8)
            .enumerate()
            .map(|(idx, (r, score))| RankingEntry {
                rank: idx + 1,
                instrument_id: r.instrument_id.clone(),
                label: r.label.clone(),
                category_label: r.category_label.clone(),
                value: score,
                secondary_value: r.real_cagr,
            })
            .collect(),
    };

    vec![
        build_ranking("period_return", "Retorno no periodo", "Retorno sobre aportes", "percent", rows, |r| r.total_return_on_invested, true),
        build_ranking("real_return", "Retorno real", "CAGR real", "percent", rows, |r| r.real_cagr, true),
        build_ranking("drawdown", "Menor queda", "Drawdown maximo", "percent", rows, |r| r.max_drawdown, true),
        build_ranking("volatility", "Baixa oscilacao", "Volatilidade anual", "percent", rows, |r| r.annual_volatility, false),
        factor_table,
    ]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ScreenerPresetResult {
    pub preset_id: String,
    pub label: String,
    pub rule_summary: String,
    pub matched_count: usize,
    pub universe_count: usize,
    pub matched_ids: Vec<String>,
}

/// Run reusable screener presets over comparison rows.
pub fn build_market_screeners(rows: &[ComparisonResultRow]) -> Vec<ScreenerPresetResult> {
    let run = |id: &str,
               label: &str,
               rule: &str,
               pred: fn(&ComparisonResultRow) -> bool,
               sort_key: fn(&ComparisonResultRow) -> f64,
               desc: bool| {
        let mut matches: Vec<&ComparisonResultRow> = rows.iter().filter(|r| pred(r)).collect();
        matches.sort_by(|a, b| {
            if desc {
                sort_key(b).total_cmp(&sort_key(a))
            } else {
                sort_key(a).total_cmp(&sort_key(b))
            }
        });
        ScreenerPresetResult {
            preset_id: id.into(),
            label: label.into(),
            rule_summary: rule.into(),
            matched_count: matches.len(),
            universe_count: rows.len(),
            matched_ids: matches
                .into_iter()
                .take(8)
                .map(|r| r.instrument_id.clone())
                .collect(),
        }
    };

    vec![
        run("positive_real_return", "Retorno real positivo", "CAGR real acima de zero.", |r| r.real_cagr > 0.0, |r| r.real_cagr, true),
        run("low_drawdown", "Queda controlada", "Drawdown maximo melhor que -10%.", |r| r.max_drawdown >= -0.10, |r| r.max_drawdown, true),
        run("low_volatility", "Baixa oscilacao", "Volatilidade anual abaixo de 12%.", |r| r.annual_volatility <= 0.12, |r| r.annual_volatility, false),
        run("income_candidates", "Candidatos a renda", "Lucro acumulado positivo e drawdown melhor que -20%.", |r| r.net_profit > 0.0 && r.max_drawdown >= -0.20, |r| r.net_profit, true),
    ]
}

// ---------------------------------------------------------------------------
// 3. Didactic Narrative Builders
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct EvidenceExplanation {
    pub kind: String,
    pub label: String,
    pub description: String,
    pub limitations: String,
    pub included_count: usize,
    pub included_labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MethodologyGuide {
    pub title: String,
    pub plain_language_summary: String,
    pub evidence_types: Vec<EvidenceExplanation>,
    pub caveats: Vec<String>,
    pub decision_profile_notes: Vec<String>,
}

pub fn build_methodology_guide(
    results: &[ComparisonResultRow],
    benchmarks: &[ComparisonResultRow],
    profile: &NormalizedDecisionProfile,
) -> MethodologyGuide {
    let mut grouped: BTreeMap<&str, Vec<&ComparisonResultRow>> = BTreeMap::new();
    for r in results {
        grouped.entry(r.source_kind.as_str()).or_default().push(r);
    }

    let mut evidence_types: Vec<EvidenceExplanation> = grouped
        .into_iter()
        .map(|(kind, rows)| {
            let (label, desc, lim) = match kind {
                "listed_security" => ("Ativo negociado", "Acoes, ETFs, FIIs e BDRs usam uma serie historica ajustada.", "Nao simula corretagem, spread ou tributacao individual."),
                "model_portfolio" => ("Carteira guiada", "Carteiras-modelo combinam ativos com rebalanceamento periodico.", "Custos, impostos e friccoes podem mudar o resultado real."),
                "fixed_income_index" => ("Indice de renda fixa", "Indices como CDI e IDkA comparam familias por duration e indexador.", "Um indice nao e um produto compravel diretamente."),
                "tesouro_direct_strategy" => ("Estrategia Tesouro Direto", "Simula compra e troca usando historico oficial de precos.", "Regra mecanica; nao substitui escolha de vencimento."),
                "selic_proxy" => ("Proxy de caixa pos-fixado", "Acompanha a SELIC/CDI diaria como base defensiva.", "Nao equivale automaticamente a um CDB ou fundo DI especifico."),
                _ => ("Referencia didatica", "Serie historica usada como comparativo didatico.", "Leia junto com as premissas e cobertura de dados."),
            };
            EvidenceExplanation {
                kind: kind.into(),
                label: label.into(),
                description: desc.into(),
                limitations: lim.into(),
                included_count: rows.len(),
                included_labels: rows.iter().take(5).map(|r| r.label.clone()).collect(),
            }
        })
        .collect();

    if !benchmarks.is_empty() {
        evidence_types.push(EvidenceExplanation {
            kind: "benchmark".into(),
            label: "Benchmark".into(),
            description: "Referencias para responder se o risco assumido superou caixa ou bolsa ampla.".into(),
            limitations: "Benchmark nao e recomendacao; e uma regua no mesmo fluxo de aportes.".into(),
            included_count: benchmarks.len(),
            included_labels: benchmarks.iter().take(5).map(|b| b.label.clone()).collect(),
        });
    }

    MethodologyGuide {
        title: "Como ler este estudo".into(),
        plain_language_summary: "Este resultado compara evidencias diferentes no mesmo fluxo de dinheiro. Pergunte o que cada linha mede, o que ela nao mede, e qual objetivo ela atende melhor.".into(),
        evidence_types,
        caveats: vec![
            "O vencedor historico nao e recomendacao automatica para hoje.".into(),
            "Compare primeiro instrumentos do mesmo tipo; depois use benchmarks para medir custo de oportunidade.".into(),
            "Retorno real e drawdown importam tanto quanto valor final.".into(),
        ],
        decision_profile_notes: build_decision_profile_notes(profile),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DecisionGuideCard {
    pub decision_id: String,
    pub label: String,
    pub best_match_id: String,
    pub best_match_label: String,
    pub metric_label: String,
    pub metric_value: f64,
    pub profile_fit_score: f64,
    pub when_it_fits: String,
    pub watch_out: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct FixedIncomeDecisionGuide {
    pub title: String,
    pub cards: Vec<DecisionGuideCard>,
}

pub fn build_fixed_income_decision_guide(
    results: &[ComparisonResultRow],
    profile: &NormalizedDecisionProfile,
) -> Option<FixedIncomeDecisionGuide> {
    let fi_rows: Vec<&ComparisonResultRow> = results
        .iter()
        .filter(|r| {
            r.category_id == "fixed_income_b3"
                || r.source_kind == "fixed_income_index"
                || r.source_kind == "tesouro_direct_strategy"
                || r.source_kind == "selic_proxy"
        })
        .collect();
    if fi_rows.is_empty() {
        return None;
    }
    let defensive = fi_rows
        .iter()
        .copied()
        .max_by(|a, b| a.max_drawdown.total_cmp(&b.max_drawdown))?;
    let best_real = fi_rows
        .iter()
        .copied()
        .max_by(|a, b| a.real_cagr.total_cmp(&b.real_cagr))?;

    Some(FixedIncomeDecisionGuide {
        title: "Guia de decisao em renda fixa".into(),
        cards: vec![
            DecisionGuideCard {
                decision_id: "liquidity_and_reserve".into(),
                label: "Reserva e liquidez".into(),
                best_match_id: defensive.instrument_id.clone(),
                best_match_label: defensive.label.clone(),
                metric_label: "Valor final".into(),
                metric_value: defensive.final_value,
                profile_fit_score: score_profile_fit(defensive, &profile.objective),
                when_it_fits: "Prioridade em estabilidade, liquidez e menor oscilacao.".into(),
                watch_out: "Pode perder em retorno real para IPCA+ em ciclos longos.".into(),
            },
            DecisionGuideCard {
                decision_id: "real_return".into(),
                label: "Proteger poder de compra".into(),
                best_match_id: best_real.instrument_id.clone(),
                best_match_label: best_real.label.clone(),
                metric_label: "CAGR real".into(),
                metric_value: best_real.real_cagr,
                profile_fit_score: score_profile_fit(best_real, &profile.objective),
                when_it_fits: "Horizontes de varios anos buscando ganho acima da inflacao.".into(),
                watch_out: "Sofre marcacao a mercado se vendido antes do prazo.".into(),
            },
        ],
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PortfolioObjectiveSummary {
    pub objective: String,
    pub objective_label: String,
    pub top_match_id: String,
    pub top_match_label: String,
    pub top_match_score: f64,
    pub summary: String,
}

pub fn build_portfolio_objective_summary(
    results: &[ComparisonResultRow],
    profile: &NormalizedDecisionProfile,
) -> Option<PortfolioObjectiveSummary> {
    let top = results.iter().max_by(|a, b| {
        score_profile_fit(a, &profile.objective)
            .total_cmp(&score_profile_fit(b, &profile.objective))
    })?;
    let score = score_profile_fit(top, &profile.objective);
    Some(PortfolioObjectiveSummary {
        objective: profile.objective.clone(),
        objective_label: profile.objective_label.clone(),
        top_match_id: top.instrument_id.clone(),
        top_match_label: top.label.clone(),
        top_match_score: score,
        summary: format!(
            "Para o objetivo '{}' em {} ano(s), {} apresentou o melhor alinhamento didatico (score {:.1}%).",
            profile.objective_label,
            profile.horizon_years,
            top.label,
            score * 100.0
        ),
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ProductRealismSummary {
    pub title: String,
    pub source_kind_counts: BTreeMap<String, usize>,
    pub investability_status: String,
    pub tax_status: String,
    pub summary: String,
}

pub fn build_product_realism_metadata(
    results: &[ComparisonResultRow],
    benchmarks: &[ComparisonResultRow],
) -> ProductRealismSummary {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut kinds: BTreeSet<&str> = BTreeSet::new();
    for r in results.iter().chain(benchmarks.iter()) {
        *counts.entry(r.source_kind.clone()).or_insert(0) += 1;
        kinds.insert(r.source_kind.as_str());
    }
    let has_non_listed = kinds.contains("selic_proxy")
        || kinds.contains("rate_proxy")
        || kinds.contains("inflation_proxy")
        || kinds.contains("fixed_income_index")
        || kinds.contains("model_portfolio");
    let has_treasury = kinds.contains("tesouro_direct_strategy");

    ProductRealismSummary {
        title: "Realismo do produto investivel".into(),
        source_kind_counts: counts,
        investability_status: if has_non_listed { "partial" } else { "modeled" }.into(),
        tax_status: if has_treasury { "partial" } else { "not_modeled" }.into(),
        summary: "Separa ativos negociaveis, Tesouro Direto, indices teoricos e proxies para evitar falsa equivalencia.".into(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StudyQualityReport {
    pub title: String,
    pub status: String,
    pub decision_grade: bool,
    pub readiness_score: f64,
    pub completed_checks: usize,
    pub total_checks: usize,
    pub summary: String,
}

pub fn build_study_quality_summary(
    result_count: usize,
    warning_count: usize,
    has_methodology: bool,
    has_realism: bool,
    has_equivalence: bool,
    has_rankings: bool,
    has_monte_carlo: bool,
) -> StudyQualityReport {
    let flags = [
        has_methodology,
        has_realism,
        has_equivalence,
        has_rankings,
        has_monte_carlo,
        warning_count == 0,
    ];
    let completed = flags.iter().filter(|&&f| f).count();
    let total = flags.len();
    let readiness_score = completed as f64 / total as f64;
    let status = if readiness_score >= 0.95 && result_count > 0 {
        "complete"
    } else {
        "partial"
    };
    StudyQualityReport {
        title: "Fechamento do estudo".into(),
        status: status.into(),
        decision_grade: false,
        readiness_score,
        completed_checks: completed,
        total_checks: total,
        summary: if status == "complete" {
            "As secoes didaticas do estudo estao presentes. Completude estrutural nao significa previsao validada.".into()
        } else {
            "O estudo esta utilizavel, mas possui checks parciais ou avisos que exigem leitura.".into()
        },
    }
}

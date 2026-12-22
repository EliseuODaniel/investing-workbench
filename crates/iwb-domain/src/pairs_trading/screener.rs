//! Universe pair screener with orientation selection, ranking, and rejection diagnostics.

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::models::{AdjustedOhlcvBar, PairsTradingConfig, UniverseAsset};
use super::statistics::{
    estimate_pair_stability, evaluate_pair_orientations, CointegrationResult, PairOrientation,
    PairStabilityResult,
};

/// Component breakdown of the screener's composite ranking score.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RankingComponents {
    pub coint_score: f64,
    pub return_corr_score: f64,
    pub level_corr_score: f64,
    pub stability_score: f64,
    pub beta_quality: f64,
    pub structural_break_penalty: f64,
    pub ranking_score: f64,
}

/// Passing pair candidate with full statistical and borrow diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairCandidateDiagnostics {
    pub pair_label: String,
    pub y_ticker: String,
    pub x_ticker: String,
    pub sector_group: String,
    pub return_corr: f64,
    pub level_corr: f64,
    pub coint_t_stat: f64,
    pub coint_pvalue: f64,
    pub adf_stat: f64,
    pub adf_pvalue: f64,
    pub beta: f64,
    pub intercept: f64,
    pub half_life: f64,
    pub y_short_score: f64,
    pub x_short_score: f64,
    pub y_borrow_rate_annual: f64,
    pub x_borrow_rate_annual: f64,
    pub y_margin_haircut: f64,
    pub x_margin_haircut: f64,
    pub y_borrow_source: String,
    pub x_borrow_source: String,
    pub ranking_score: f64,
    pub ranking_components: RankingComponents,
    pub stability: PairStabilityResult,
}

/// Rejected pair candidate with explicit rejection reason tags.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RejectedPairDiagnostics {
    pub pair_label: String,
    pub y_ticker: String,
    pub x_ticker: String,
    pub sector_group: String,
    pub return_corr: f64,
    pub level_corr: f64,
    pub coint_pvalue: f64,
    pub adf_pvalue: f64,
    pub beta: f64,
    pub half_life: f64,
    pub ranking_score: f64,
    pub stability: PairStabilityResult,
    pub rejection_reasons: Vec<String>,
}

/// Output of `screen_universe_pairs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct UniverseScreenerResult {
    pub candidates: Vec<PairCandidateDiagnostics>,
    pub rejected_pairs: Vec<RejectedPairDiagnostics>,
    pub rejection_summary: BTreeMap<String, usize>,
}

/// Evaluate all candidate rejection rules matching `PairsTradingService._candidate_rejection_reasons`.
pub fn candidate_rejection_reasons(
    metrics: &CointegrationResult,
    stability: &PairStabilityResult,
    config: &PairsTradingConfig,
    require_cointegration: bool,
) -> Vec<String> {
    let mut reasons = Vec::new();
    let beta_abs = metrics.beta.abs();
    if !metrics.beta.is_finite() || metrics.beta <= 0.0 {
        reasons.push("non_positive_beta".to_string());
    }
    if beta_abs < config.min_beta_abs {
        reasons.push("beta_too_small".to_string());
    }
    if beta_abs > config.max_beta_abs {
        reasons.push("beta_too_large".to_string());
    }
    if metrics.return_corr < config.min_return_corr {
        reasons.push("low_return_corr".to_string());
    }
    if metrics.level_corr < config.min_level_corr {
        reasons.push("low_level_corr".to_string());
    }
    if require_cointegration && metrics.coint_pvalue > config.max_coint_pvalue {
        reasons.push("weak_cointegration".to_string());
    }
    if !metrics.half_life.is_finite() {
        reasons.push("invalid_half_life".to_string());
    } else if metrics.half_life < config.min_half_life {
        reasons.push("half_life_too_short".to_string());
    } else if metrics.half_life > config.max_half_life {
        reasons.push("half_life_too_long".to_string());
    }
    if stability.stability_score < config.min_stability_score {
        reasons.push("low_stability".to_string());
    }
    if stability.structural_break_risk > config.max_structural_break_risk {
        reasons.push("structural_break_risk".to_string());
    }
    reasons
}

/// Compute composite ranking score and components matching `PairsTradingService._candidate_ranking_components`.
pub fn candidate_ranking_components(
    metrics: &CointegrationResult,
    stability: &PairStabilityResult,
    config: &PairsTradingConfig,
) -> RankingComponents {
    let beta_abs = metrics.beta.abs();
    let beta_quality = (1.0
        - (beta_abs.max(1e-9).ln().abs() / config.max_beta_abs.max(1.0001).ln().max(1e-9)))
    .clamp(0.0, 1.0);
    let coint_score = 1.0 - metrics.coint_pvalue.clamp(0.0, 1.0);
    let return_corr_score = ((metrics.return_corr + 1.0) / 2.0).clamp(0.0, 1.0);
    let level_corr_score = ((metrics.level_corr + 1.0) / 2.0).clamp(0.0, 1.0);
    let stability_score = stability.stability_score.clamp(0.0, 1.0);
    let structural_break_penalty = stability.structural_break_risk.clamp(0.0, 1.0);
    let ranking_score = ((0.28 * coint_score)
        + (0.16 * return_corr_score)
        + (0.10 * level_corr_score)
        + (0.31 * stability_score)
        + (0.15 * beta_quality)
        - (0.08 * structural_break_penalty))
        .clamp(0.0, 1.0);

    RankingComponents {
        coint_score,
        return_corr_score,
        level_corr_score,
        stability_score,
        beta_quality,
        structural_break_penalty,
        ranking_score,
    }
}

/// Screen all same-sector pairs across an eligible universe on `formation_dates`.
pub fn screen_universe_pairs(
    eligible_assets: &[UniverseAsset],
    adjusted_data: &HashMap<String, BTreeMap<NaiveDate, AdjustedOhlcvBar>>,
    formation_dates: &[NaiveDate],
    config: &PairsTradingConfig,
    require_cointegration: bool,
    top_n: usize,
) -> UniverseScreenerResult {
    let asset_map: BTreeMap<&str, &UniverseAsset> = eligible_assets
        .iter()
        .map(|a| (a.ticker.as_str(), a))
        .collect();
    let tickers: Vec<&str> = asset_map.keys().copied().collect();

    let mut candidates = Vec::new();
    let mut rejected_pairs = Vec::new();
    let mut rejection_summary: BTreeMap<String, usize> = BTreeMap::new();

    for (left_idx, &left) in tickers.iter().enumerate() {
        let left_asset = asset_map[left];
        for &right in &tickers[left_idx + 1..] {
            let right_asset = asset_map[right];
            if left_asset.sector_group != right_asset.sector_group {
                continue;
            }
            let (Some(left_bars), Some(right_bars)) =
                (adjusted_data.get(left), adjusted_data.get(right))
            else {
                continue;
            };

            let mut left_series = Vec::with_capacity(formation_dates.len());
            let mut right_series = Vec::with_capacity(formation_dates.len());
            for &d in formation_dates {
                if let (Some(lb), Some(rb)) = (left_bars.get(&d), right_bars.get(&d)) {
                    left_series.push(lb.close_sa);
                    right_series.push(rb.close_sa);
                }
            }
            if left_series.len() < 4 {
                continue;
            }

            let (orientation, metrics) = evaluate_pair_orientations(&left_series, &right_series);
            let (y_ticker, x_ticker, y_series, x_series) = match orientation {
                PairOrientation::Ab => (left, right, &left_series, &right_series),
                PairOrientation::Ba => (right, left, &right_series, &left_series),
            };
            let y_asset = asset_map[y_ticker];
            let x_asset = asset_map[x_ticker];

            let stability = estimate_pair_stability(
                y_series,
                x_series,
                config.max_coint_pvalue,
                config.min_half_life,
                config.max_half_life,
            );
            let reasons =
                candidate_rejection_reasons(&metrics, &stability, config, require_cointegration);
            let ranking_components = candidate_ranking_components(&metrics, &stability, config);
            let ranking_score = ranking_components.ranking_score;
            let pair_label = format!("{y_ticker}~{x_ticker}");

            if !reasons.is_empty() {
                for r in &reasons {
                    *rejection_summary.entry(r.clone()).or_insert(0) += 1;
                }
                rejected_pairs.push(RejectedPairDiagnostics {
                    pair_label,
                    y_ticker: y_ticker.to_string(),
                    x_ticker: x_ticker.to_string(),
                    sector_group: y_asset.sector_group.clone(),
                    return_corr: metrics.return_corr,
                    level_corr: metrics.level_corr,
                    coint_pvalue: metrics.coint_pvalue,
                    adf_pvalue: metrics.adf_pvalue,
                    beta: metrics.beta,
                    half_life: metrics.half_life,
                    ranking_score,
                    stability,
                    rejection_reasons: reasons,
                });
                continue;
            }

            candidates.push(PairCandidateDiagnostics {
                pair_label,
                y_ticker: y_ticker.to_string(),
                x_ticker: x_ticker.to_string(),
                sector_group: y_asset.sector_group.clone(),
                return_corr: metrics.return_corr,
                level_corr: metrics.level_corr,
                coint_t_stat: metrics.coint_t_stat,
                coint_pvalue: metrics.coint_pvalue,
                adf_stat: metrics.adf_stat,
                adf_pvalue: metrics.adf_pvalue,
                beta: metrics.beta,
                intercept: metrics.intercept,
                half_life: metrics.half_life,
                y_short_score: y_asset.short_score,
                x_short_score: x_asset.short_score,
                y_borrow_rate_annual: y_asset.borrow_proxy_rate_annual,
                x_borrow_rate_annual: x_asset.borrow_proxy_rate_annual,
                y_margin_haircut: y_asset.margin_haircut,
                x_margin_haircut: x_asset.margin_haircut,
                y_borrow_source: y_asset.borrow_source.clone(),
                x_borrow_source: x_asset.borrow_source.clone(),
                ranking_score,
                ranking_components,
                stability,
            });
        }
    }

    candidates.sort_by(|a, b| {
        (-a.ranking_score)
            .total_cmp(&(-b.ranking_score))
            .then_with(|| a.coint_pvalue.total_cmp(&b.coint_pvalue))
            .then_with(|| (-a.return_corr).total_cmp(&(-b.return_corr)))
    });
    rejected_pairs.sort_by(|a, b| {
        (-a.ranking_score)
            .total_cmp(&(-b.ranking_score))
            .then_with(|| a.coint_pvalue.total_cmp(&b.coint_pvalue))
            .then_with(|| (-a.return_corr).total_cmp(&(-b.return_corr)))
    });

    candidates.truncate(top_n);
    rejected_pairs.truncate(top_n);

    UniverseScreenerResult {
        candidates,
        rejected_pairs,
        rejection_summary,
    }
}

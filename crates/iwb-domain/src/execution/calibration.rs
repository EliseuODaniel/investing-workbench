//! Chronological 80/20 observed-fill calibration for the square-root execution cost model.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{DomainError, DomainResult};

use super::OrderSide;
use super::costs::ExecutionCostModelName;

pub const CALIBRATION_SCHEMA_VERSION: &str = "iwb.execution-calibration.v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ObservedFill {
    pub timestamp: DateTime<Utc>,
    pub side: OrderSide,
    pub reference_price: f64,
    pub fill_price: f64,
    pub quantity: f64,
    pub market_volume: f64,
    pub trailing_volatility: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CalibrationSplit {
    pub method: String,
    pub train_samples: usize,
    pub holdout_samples: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CalibrationParameters {
    pub execution_cost_model: ExecutionCostModelName,
    pub spread_bps: f64,
    pub impact_coefficient: f64,
    pub impact_fallback_bps: f64,
    pub max_impact_bps: f64,
    pub default_daily_volatility: f64,
    pub max_volume_participation: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CalibrationValidation {
    pub status: String,
    pub train_r_squared: f64,
    pub holdout_mae_bps: f64,
    pub fixed_baseline_mae_bps: f64,
    pub beats_fixed_baseline: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CalibrationSource {
    pub sample_count: usize,
    pub start_timestamp: DateTime<Utc>,
    pub end_timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionCalibrationProfile {
    pub schema_version: String,
    pub source: CalibrationSource,
    pub split: CalibrationSplit,
    pub parameters: CalibrationParameters,
    pub validation: CalibrationValidation,
    pub limitations: Vec<String>,
}

struct NormalizedFill {
    timestamp: DateTime<Utc>,
    adverse_cost_rate: f64,
    participation_rate: f64,
    trailing_volatility: f64,
}

pub fn calibrate_observed_fills(
    fills: &[ObservedFill],
    minimum_samples: usize,
) -> DomainResult<ExecutionCalibrationProfile> {
    let mut normalized: Vec<NormalizedFill> = fills
        .iter()
        .filter_map(|fill| {
            if !(fill.reference_price.is_finite()
                && fill.reference_price > 0.0
                && fill.fill_price.is_finite()
                && fill.fill_price > 0.0
                && fill.quantity.is_finite()
                && fill.quantity > 0.0
                && fill.market_volume.is_finite()
                && fill.market_volume > 0.0
                && fill.trailing_volatility.is_finite()
                && fill.trailing_volatility > 0.0)
            {
                return None;
            }
            let direction = match fill.side {
                OrderSide::Buy => 1.0,
                OrderSide::Sell => -1.0,
            };
            let adverse_cost_rate = direction * (fill.fill_price / fill.reference_price - 1.0);
            let participation_rate = fill.quantity / fill.market_volume;
            if adverse_cost_rate >= 0.0 && participation_rate > 0.0 && participation_rate <= 1.0 {
                Some(NormalizedFill {
                    timestamp: fill.timestamp,
                    adverse_cost_rate,
                    participation_rate,
                    trailing_volatility: fill.trailing_volatility,
                })
            } else {
                None
            }
        })
        .collect();

    normalized.sort_by_key(|item| item.timestamp);

    let n = normalized.len();
    if n < minimum_samples {
        return Err(DomainError::InvalidInput(format!(
            "Execution calibration requires at least {minimum_samples} valid fills; observed {n}."
        )));
    }

    let split_low = minimum_samples.saturating_sub(6.max(minimum_samples / 5));
    let mut split = ((n as f64 * 0.8) as usize).max(split_low);
    split = split.min(n.saturating_sub(6));
    if split == 0 || split >= n {
        return Err(DomainError::InvalidInput(
            "Unable to form non-empty chronological train/holdout split.".into(),
        ));
    }

    let train = &normalized[..split];
    let holdout = &normalized[split..];

    let (intercept, coefficient) = fit_non_negative_linear(train);
    let train_actual: Vec<f64> = train.iter().map(|r| r.adverse_cost_rate).collect();
    let train_pred = predict(train, intercept, coefficient);
    let holdout_actual: Vec<f64> = holdout.iter().map(|r| r.adverse_cost_rate).collect();
    let holdout_pred = predict(holdout, intercept, coefficient);

    let fixed_baseline = linear_quantile(&train_actual, 0.5);
    let baseline_pred = vec![fixed_baseline; holdout.len()];

    let train_r2 = r_squared(&train_actual, &train_pred);
    let holdout_mae_bps = mae_bps(&holdout_actual, &holdout_pred);
    let baseline_mae_bps = mae_bps(&holdout_actual, &baseline_pred);
    let improved = holdout_mae_bps < baseline_mae_bps;

    let all_adverse: Vec<f64> = normalized.iter().map(|r| r.adverse_cost_rate).collect();
    let residual_impact: Vec<f64> = normalized
        .iter()
        .map(|r| (r.adverse_cost_rate - intercept).max(0.0))
        .collect();
    let all_vol: Vec<f64> = normalized.iter().map(|r| r.trailing_volatility).collect();
    let all_part: Vec<f64> = normalized.iter().map(|r| r.participation_rate).collect();

    Ok(ExecutionCalibrationProfile {
        schema_version: CALIBRATION_SCHEMA_VERSION.to_string(),
        source: CalibrationSource {
            sample_count: n,
            start_timestamp: normalized[0].timestamp,
            end_timestamp: normalized[n - 1].timestamp,
        },
        split: CalibrationSplit {
            method: "chronological_80_20".to_string(),
            train_samples: train.len(),
            holdout_samples: holdout.len(),
        },
        parameters: CalibrationParameters {
            execution_cost_model: ExecutionCostModelName::SquareRoot,
            spread_bps: round_to(intercept.max(0.0) * 20_000.0, 6),
            impact_coefficient: round_to(coefficient.max(0.0), 8),
            impact_fallback_bps: round_to(linear_quantile(&all_adverse, 0.90) * 10_000.0, 6),
            max_impact_bps: round_to(linear_quantile(&residual_impact, 0.99) * 10_000.0, 6),
            default_daily_volatility: round_to(linear_quantile(&all_vol, 0.50), 8),
            max_volume_participation: round_to(linear_quantile(&all_part, 0.95).min(1.0), 8),
        },
        validation: CalibrationValidation {
            status: if improved {
                "holdout_improved".to_string()
            } else {
                "holdout_not_improved".to_string()
            },
            train_r_squared: round_to(train_r2, 8),
            holdout_mae_bps: round_to(holdout_mae_bps, 6),
            fixed_baseline_mae_bps: round_to(baseline_mae_bps, 6),
            beats_fixed_baseline: improved,
        },
        limitations: vec![
            "The profile describes the supplied fills and is not a guarantee of future costs."
                .to_string(),
            "Recalibrate after material broker, venue, asset, order-size, or regime changes."
                .to_string(),
        ],
    })
}

fn feature_x(row: &NormalizedFill) -> f64 {
    row.trailing_volatility * row.participation_rate.sqrt()
}

fn fit_non_negative_linear(rows: &[NormalizedFill]) -> (f64, f64) {
    let n = rows.len() as f64;
    let xs: Vec<f64> = rows.iter().map(feature_x).collect();
    let ys: Vec<f64> = rows.iter().map(|r| r.adverse_cost_rate).collect();

    let sum_x: f64 = xs.iter().sum();
    let sum_y: f64 = ys.iter().sum();
    let sum_xx: f64 = xs.iter().map(|x| x * x).sum();
    let sum_xy: f64 = xs.iter().zip(ys.iter()).map(|(x, y)| x * y).sum();

    let mut candidates = vec![
        ((sum_y / n).max(0.0), 0.0),
        (
            0.0,
            if sum_xx > 0.0 {
                (sum_xy / sum_xx).max(0.0)
            } else {
                0.0
            },
        ),
    ];

    let det = n * sum_xx - sum_x * sum_x;
    if det.abs() > 1e-18 {
        let a = (sum_xx * sum_y - sum_x * sum_xy) / det;
        let b = (n * sum_xy - sum_x * sum_y) / det;
        if a >= 0.0 && b >= 0.0 {
            candidates.push((a, b));
        }
    }

    candidates
        .into_iter()
        .min_by(|(a1, b1), (a2, b2)| {
            let sse1: f64 = xs
                .iter()
                .zip(ys.iter())
                .map(|(x, y)| (y - (a1 + b1 * x)).powi(2))
                .sum();
            let sse2: f64 = xs
                .iter()
                .zip(ys.iter())
                .map(|(x, y)| (y - (a2 + b2 * x)).powi(2))
                .sum();
            sse1.total_cmp(&sse2)
        })
        .unwrap_or((0.0, 0.0))
}

fn predict(rows: &[NormalizedFill], intercept: f64, coefficient: f64) -> Vec<f64> {
    rows.iter()
        .map(|row| intercept + coefficient * feature_x(row))
        .collect()
}

fn r_squared(actual: &[f64], predicted: &[f64]) -> f64 {
    if actual.is_empty() {
        return 0.0;
    }
    let mean = actual.iter().sum::<f64>() / actual.len() as f64;
    let residual: f64 = actual
        .iter()
        .zip(predicted.iter())
        .map(|(a, p)| (a - p).powi(2))
        .sum();
    let centered: f64 = actual.iter().map(|a| (a - mean).powi(2)).sum();
    if centered <= 0.0 {
        0.0
    } else {
        1.0 - residual / centered
    }
}

fn mae_bps(actual: &[f64], predicted: &[f64]) -> f64 {
    if actual.is_empty() {
        return 0.0;
    }
    let mean_abs = actual
        .iter()
        .zip(predicted.iter())
        .map(|(a, p)| (a - p).abs())
        .sum::<f64>()
        / actual.len() as f64;
    mean_abs * 10_000.0
}

/// Linear interpolation quantile matching NumPy/Pandas default (`method='linear'`).
pub(crate) fn linear_quantile(values: &[f64], q: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (n - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

fn round_to(value: f64, decimals: i32) -> f64 {
    let factor = 10_f64.powi(decimals);
    (value * factor).round() / factor
}

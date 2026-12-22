//! Selection-bias diagnostics: Expected Maximum Sharpe, Deflated Sharpe Ratio (DSR),
//! and Combinatorially Symmetric Cross-Validation / Probability of Backtest Overfitting (CSCV / PBO).

use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};
use utoipa::ToSchema;

use crate::execution::calibration::linear_quantile;

use super::metrics::sample_std;

#[allow(clippy::approx_constant)]
pub const EULER_MASCHERONI: f64 = 0.5772156649015329;

/// Estimate the annualized Sharpe hurdle induced by selecting the best observed trial.
pub fn expected_maximum_sharpe(sharpe_ratios: &[f64]) -> f64 {
    let trial_count = sharpe_ratios.len();
    if trial_count <= 1 {
        return 0.0;
    }
    let std_dev = sample_std(sharpe_ratios);
    if !std_dev.is_finite() || std_dev == 0.0 {
        return 0.0;
    }
    let norm = Normal::new(0.0, 1.0).expect("standard normal");
    let n = trial_count as f64;
    let first = norm.inverse_cdf(1.0 - (1.0 / n));
    let second = norm.inverse_cdf(1.0 - (1.0 / (n * std::f64::consts::E)));
    let weighted_quantile = (1.0 - EULER_MASCHERONI) * first + EULER_MASCHERONI * second;
    std_dev * weighted_quantile
}

/// Return Deflated Sharpe Ratio (DSR) probability after selection and non-normality adjustments.
pub fn deflated_sharpe_probability(
    observed_annual_sharpe: f64,
    benchmark_annual_sharpe: f64,
    observations: usize,
    skewness: f64,
    kurtosis: f64,
    periods_per_year: f64,
) -> Option<f64> {
    if observations < 2 || periods_per_year <= 0.0 || !periods_per_year.is_finite() {
        return None;
    }
    let scale = periods_per_year.sqrt();
    let observed = observed_annual_sharpe / scale;
    let benchmark = benchmark_annual_sharpe / scale;
    let denom_sq =
        1.0 - (skewness * observed) + (((kurtosis - 1.0) / 4.0) * observed * observed);
    if denom_sq <= 0.0 || !denom_sq.is_finite() {
        return None;
    }
    let statistic = (observed - benchmark) * ((observations - 1) as f64).sqrt() / denom_sq.sqrt();
    let norm = Normal::new(0.0, 1.0).expect("standard normal");
    Some(norm.cdf(statistic))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CscvPboResult {
    pub status: String,
    pub probability: Option<f64>,
    pub observation_count: usize,
    pub strategy_count: usize,
    pub partition_count: Option<usize>,
    pub combination_count: usize,
    pub median_selected_oos_relative_rank: Option<f64>,
    pub logit_median: Option<f64>,
}

/// Estimate Probability of Backtest Overfitting (PBO) using CSCV.
///
/// `strategy_returns` is column-major: each inner `Vec<f64>` is one strategy's return series.
/// Rows containing any non-finite value across strategies are dropped (aligned intersection).
pub fn probability_of_backtest_overfitting(
    strategy_returns: &[Vec<f64>],
    requested_partitions: usize,
) -> CscvPboResult {
    let strategy_count = strategy_returns.len();
    let min_len = strategy_returns.iter().map(Vec::len).min().unwrap_or(0);

    // Filter rows where all strategies are finite
    let mut valid_rows: Vec<usize> = Vec::with_capacity(min_len);
    for r in 0..min_len {
        if strategy_returns.iter().all(|col| col[r].is_finite()) {
            valid_rows.push(r);
        }
    }
    let observation_count = valid_rows.len();

    if strategy_count < 2 || observation_count < 20 {
        return insufficient_pbo(observation_count, strategy_count);
    }

    let mut partition_count = requested_partitions.min(observation_count / 5);
    if partition_count % 2 == 1 {
        partition_count -= 1;
    }
    if partition_count < 4 {
        return insufficient_pbo(observation_count, strategy_count);
    }

    // Build partitions matching numpy.array_split(np.arange(observation_count), partition_count)
    let base_size = observation_count / partition_count;
    let remainder = observation_count % partition_count;
    let mut partitions: Vec<Vec<usize>> = Vec::with_capacity(partition_count);
    let mut cursor = 0usize;
    for p in 0..partition_count {
        let size = base_size + usize::from(p < remainder);
        partitions.push(valid_rows[cursor..cursor + size].to_vec());
        cursor += size;
    }

    let half = partition_count / 2;
    let combos = combinations(partition_count, half);
    let mut logits = Vec::with_capacity(combos.len());
    let mut selected_oos_ranks = Vec::with_capacity(combos.len());

    for train_parts in &combos {
        let mut train_ids = Vec::new();
        let mut test_ids = Vec::new();
        for (p_idx, part) in partitions.iter().enumerate() {
            if train_parts.contains(&p_idx) {
                train_ids.extend_from_slice(part);
            } else {
                test_ids.extend_from_slice(part);
            }
        }

        let train_sharpes = sample_sharpes(strategy_returns, &train_ids);
        let test_sharpes = sample_sharpes(strategy_returns, &test_ids);

        // Select strategy with highest in-sample Sharpe (first on tie, matching pandas idxmax)
        let mut selected = 0usize;
        let mut best_val = train_sharpes[0];
        for (idx, &val) in train_sharpes.iter().enumerate().skip(1) {
            if val > best_val {
                best_val = val;
                selected = idx;
            }
        }

        let ranks = average_ranks_ascending(&test_sharpes);
        let raw_rank = ranks[selected] / (strategy_count as f64 + 1.0);
        let relative_rank = raw_rank.clamp(f64::EPSILON, 1.0 - f64::EPSILON);
        selected_oos_ranks.push(relative_rank);
        logits.push((relative_rank / (1.0 - relative_rank)).ln());
    }

    let overfit_count = logits.iter().filter(|&&l| l <= 0.0).count();
    let pbo = overfit_count as f64 / logits.len() as f64;
    let median_rank = linear_quantile(&selected_oos_ranks, 0.5);
    let logit_median = linear_quantile(&logits, 0.5);

    CscvPboResult {
        status: "estimated".to_string(),
        probability: Some(pbo),
        observation_count,
        strategy_count,
        partition_count: Some(partition_count),
        combination_count: logits.len(),
        median_selected_oos_relative_rank: Some(median_rank),
        logit_median: Some(logit_median),
    }
}

fn insufficient_pbo(observations: usize, strategies: usize) -> CscvPboResult {
    CscvPboResult {
        status: "insufficient_data".to_string(),
        probability: None,
        observation_count: observations,
        strategy_count: strategies,
        partition_count: None,
        combination_count: 0,
        median_selected_oos_relative_rank: None,
        logit_median: None,
    }
}

fn sample_sharpes(strategy_returns: &[Vec<f64>], row_ids: &[usize]) -> Vec<f64> {
    strategy_returns
        .iter()
        .map(|col| {
            let vals: Vec<f64> = row_ids.iter().map(|&r| col[r]).collect();
            if vals.len() < 2 {
                return f64::NEG_INFINITY;
            }
            let mean = vals.iter().sum::<f64>() / vals.len() as f64;
            let std = sample_std(&vals);
            if std == 0.0 || !std.is_finite() {
                f64::NEG_INFINITY
            } else {
                let s = mean / std;
                if s.is_finite() { s } else { f64::NEG_INFINITY }
            }
        })
        .collect()
}

/// 1-based ascending average ranks matching `pandas.Series.rank(method='average', ascending=True)`.
fn average_ranks_ascending(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| values[a].total_cmp(&values[b]));

    let mut ranks = vec![0.0; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && values[order[j]] == values[order[i]] {
            j += 1;
        }
        // Average of 1-based positions (i+1 ..= j)
        let avg_rank = ((i + 1 + j) as f64) / 2.0;
        for &idx in &order[i..j] {
            ranks[idx] = avg_rank;
        }
        i = j;
    }
    ranks
}

fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut result = Vec::new();
    let mut current = Vec::with_capacity(k);
    fn backtrack(
        start: usize,
        n: usize,
        k: usize,
        current: &mut Vec<usize>,
        result: &mut Vec<Vec<usize>>,
    ) {
        if current.len() == k {
            result.push(current.clone());
            return;
        }
        let needed = k - current.len();
        for i in start..=(n - needed) {
            current.push(i);
            backtrack(i + 1, n, k, current, result);
            current.pop();
        }
    }
    if k <= n {
        backtrack(0, n, k, &mut current, &mut result);
    }
    result
}

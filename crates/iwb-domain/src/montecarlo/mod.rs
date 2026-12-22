use rand::SeedableRng;
use rand_distr::{Distribution, StudentT};
use rand_pcg::Pcg64;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonteCarloMethod {
    TradeResample,
    BlockBootstrap,
    ParametricNormal,
    StudentTRetirement,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloRequest {
    pub run_id: Option<String>,
    pub method: MonteCarloMethod,
    pub simulations: u32,
    pub horizon_steps: u32,
    pub seed: u64,
    pub block_size: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloPercentileBand {
    pub step: u32,
    pub p05: f64,
    pub p25: f64,
    pub p50: f64,
    pub p75: f64,
    pub p95: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloResult {
    pub montecarlo_id: String,
    pub simulations: u32,
    pub seed: u64,
    pub median_terminal_value: f64,
    pub p05_terminal_value: f64,
    pub p95_terminal_value: f64,
    pub probability_of_loss_pct: f64,
    pub bands: Vec<MonteCarloPercentileBand>,
}

/// Request for the 5,000-path Student-t (df=5) retirement withdrawal Monte Carlo simulator.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RetirementMonteCarloRequest {
    pub capital: f64,
    pub monthly_withdrawal: f64,
    pub horizon_months: u32,
    pub monthly_base_return: f64,
    pub monthly_volatility: f64,
    pub seed_label: String,
    #[serde(default = "default_simulation_count")]
    pub simulation_count: usize,
    #[serde(default = "default_degrees_of_freedom")]
    pub degrees_of_freedom: f64,
}

fn default_simulation_count() -> usize {
    5_000
}

fn default_degrees_of_freedom() -> f64 {
    5.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RetirementPercentiles {
    pub final_balance_p05: f64,
    pub final_balance_p10: f64,
    pub final_balance_p25: f64,
    pub final_balance_p50: f64,
    pub final_balance_p75: f64,
    pub final_balance_p90: f64,
    pub final_balance_p95: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct SamplePath {
    pub path_index: usize,
    pub final_balance: f64,
    pub lowest_balance: f64,
    pub exhaustion_month: Option<u32>,
    pub survived_horizon: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RetirementMonteCarloResult {
    pub title: String,
    pub simulation_count: usize,
    pub shock_distribution: String,
    pub degrees_of_freedom: f64,
    pub random_generator: String,
    pub implementation: String,
    pub seed: u32,
    pub success_count: usize,
    pub success_rate: f64,
    pub percentiles: RetirementPercentiles,
    pub median_exhaustion_month: Option<f64>,
    pub median_exhaustion_year: Option<f64>,
    pub sample_paths: Vec<SamplePath>,
    pub methodology: String,
}

/// Deterministic per-asset seed matching Python's `_stable_seed`.
pub fn stable_seed(label: &str) -> u32 {
    let mut seed: u64 = 17;
    for ch in label.chars() {
        seed = (seed * 31 + ch as u64) % 2_147_483_647;
    }
    seed as u32
}

/// Linear-interpolated percentile on a sorted slice (matching Python `_percentile`).
pub fn percentile_sorted(sorted: &[f64], pct: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let position = pct.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = (lower + 1).min(sorted.len() - 1);
    let weight = position - lower as f64;
    sorted[lower] * (1.0 - weight) + sorted[upper] * weight
}

/// Run the 5,000-path parallel (`rayon`) Student-t retirement withdrawal Monte Carlo simulation.
///
/// Uses deterministic per-path PCG64 streams derived from `stable_seed(&req.seed_label)` so
/// parallel execution across threads is 100% reproducible regardless of core count.
pub fn run_retirement_monte_carlo(req: &RetirementMonteCarloRequest) -> RetirementMonteCarloResult {
    let simulation_count = req.simulation_count.max(1);
    let df = if req.degrees_of_freedom > 2.0 {
        req.degrees_of_freedom
    } else {
        5.0
    };
    let seed = stable_seed(&req.seed_label);
    let initial_capital = req.capital.max(0.0);
    let monthly_withdrawal = req.monthly_withdrawal.max(0.0);
    let horizon_months = req.horizon_months;
    let base_ret = req.monthly_base_return;
    let vol = req.monthly_volatility.max(0.0);
    let variance_normalizer = ((df - 2.0) / df).sqrt();
    let t_dist = StudentT::new(df).expect("df > 2.0 is valid for StudentT");

    // Simulate all paths in parallel with deterministic per-path PCG64 streams.
    let path_outcomes: Vec<(f64, f64, Option<u32>)> = (0..simulation_count)
        .into_par_iter()
        .map(|path_idx| {
            // Derive a deterministic, independent PCG64 stream for each path using SplitMix64 mixing.
            let mixed_seed = splitmix64((seed as u64).wrapping_add((path_idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            let mut rng = Pcg64::seed_from_u64(mixed_seed);

            let mut balance = initial_capital;
            let mut lowest_balance = initial_capital;
            let mut exhaustion_month: Option<u32> = None;

            for month in 1..=horizon_months {
                let raw_t = t_dist.sample(&mut rng);
                let standardized = raw_t * variance_normalizer;
                let monthly_return = (base_ret + standardized * vol).clamp(-0.80, 0.80);
                balance = (balance * (1.0 + monthly_return) - monthly_withdrawal).max(0.0);
                if balance < lowest_balance {
                    lowest_balance = balance;
                }
                if balance <= 0.0 && exhaustion_month.is_none() {
                    exhaustion_month = Some(month);
                }
            }

            (balance, lowest_balance, exhaustion_month)
        })
        .collect();

    let mut final_balances: Vec<f64> = Vec::with_capacity(simulation_count);
    let mut exhaustion_months: Vec<f64> = Vec::new();
    let mut success_count = 0usize;

    for &(final_bal, _, exh) in &path_outcomes {
        final_balances.push(final_bal);
        match exh {
            None => success_count += 1,
            Some(m) => exhaustion_months.push(m as f64),
        }
    }

    final_balances.sort_by(|a, b| a.total_cmp(b));
    exhaustion_months.sort_by(|a, b| a.total_cmp(b));

    let median_exhaustion_month = if exhaustion_months.is_empty() {
        None
    } else {
        Some(percentile_sorted(&exhaustion_months, 0.50))
    };
    let median_exhaustion_year =
        median_exhaustion_month.map(|m| ((m / 12.0) * 10.0).round() / 10.0);

    let sample_paths: Vec<SamplePath> = path_outcomes
        .iter()
        .take(5)
        .enumerate()
        .map(|(idx, &(final_balance, lowest_balance, exhaustion_month))| SamplePath {
            path_index: idx + 1,
            final_balance,
            lowest_balance,
            exhaustion_month,
            survived_horizon: exhaustion_month.is_none(),
        })
        .collect();

    RetirementMonteCarloResult {
        title: "Monte Carlo estocastico mensal".to_string(),
        simulation_count,
        shock_distribution: "student_t".to_string(),
        degrees_of_freedom: df,
        random_generator: "pcg64".to_string(),
        implementation: "rayon_parallel_pcg64".to_string(),
        seed,
        success_count,
        success_rate: success_count as f64 / simulation_count as f64,
        percentiles: RetirementPercentiles {
            final_balance_p05: percentile_sorted(&final_balances, 0.05),
            final_balance_p10: percentile_sorted(&final_balances, 0.10),
            final_balance_p25: percentile_sorted(&final_balances, 0.25),
            final_balance_p50: percentile_sorted(&final_balances, 0.50),
            final_balance_p75: percentile_sorted(&final_balances, 0.75),
            final_balance_p90: percentile_sorted(&final_balances, 0.90),
            final_balance_p95: percentile_sorted(&final_balances, 0.95),
        },
        median_exhaustion_month,
        median_exhaustion_year,
        sample_paths,
        methodology: "Simula choques mensais Student-t com caudas pesadas em torno do retorno real historico. E deterministico pela seed e continua condicionado as premissas historicas de retorno e volatilidade.".to_string(),
    }
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_seed_matches_python_reference() {
        assert_eq!(stable_seed("SARDINHA40_B3"), 1_701_562_729);
        assert_eq!(stable_seed("STRESS_HIGH_WD"), 215_964_011);
        assert_eq!(stable_seed("CONSERVATIVE_20Y"), 1_244_090_556);
    }

    #[test]
    fn retirement_mc_is_deterministic_and_distributionally_accurate() {
        let req = RetirementMonteCarloRequest {
            capital: 500_000.0,
            monthly_withdrawal: 2_000.0,
            horizon_months: 360,
            monthly_base_return: 0.004,
            monthly_volatility: 0.035,
            seed_label: "SARDINHA40_B3".into(),
            simulation_count: 5_000,
            degrees_of_freedom: 5.0,
        };
        let r1 = run_retirement_monte_carlo(&req);
        let r2 = run_retirement_monte_carlo(&req);
        assert_eq!(r1, r2);
        // Distributional parity with golden (~0.6874 +/- 0.03)
        assert!((r1.success_rate - 0.6874).abs() < 0.03);
        assert!(r1.percentiles.final_balance_p50 > 180_000.0);
        assert!(r1.percentiles.final_balance_p50 < 320_000.0);
    }
}

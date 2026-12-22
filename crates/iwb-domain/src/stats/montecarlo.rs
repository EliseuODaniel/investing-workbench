//! Moving-Block Bootstrap Monte Carlo over capital-scale-invariant normalized trade returns.

use rand::Rng;
use rand::seq::SliceRandom;
use rand_pcg::Pcg64Mcg;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::backtest::{EquityPoint, Trade};
use crate::error::{DomainError, DomainResult};
use crate::execution::calibration::linear_quantile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum MonteCarloMethod {
    Shuffle,
    Bootstrap,
    #[default]
    MovingBlockBootstrap,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloPathStats {
    pub final_equity: f64,
    pub total_return: f64,
    pub max_drawdown: f64,
    pub min_equity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloSimulationPoint {
    pub simulation_number: usize,
    pub final_equity: f64,
    pub total_return: f64,
    pub max_drawdown: f64,
    pub min_equity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MonteCarloStrategySummary {
    pub strategy_name: String,
    pub trade_count: usize,
    pub simulation_count: usize,
    pub method: MonteCarloMethod,
    pub block_size: Option<usize>,
    pub actual_final_equity: f64,
    pub actual_total_return: f64,
    pub actual_max_drawdown: f64,
    pub loss_probability: f64,
    pub ruin_probability: f64,
    pub percentile_05_final_equity: f64,
    pub median_final_equity: f64,
    pub percentile_95_final_equity: f64,
    pub percentile_05_total_return: f64,
    pub median_total_return: f64,
    pub percentile_95_total_return: f64,
    pub percentile_05_max_drawdown: f64,
    pub median_max_drawdown: f64,
    pub percentile_95_max_drawdown: f64,
    pub worst_final_equity: f64,
    pub best_final_equity: f64,
    pub warnings: Vec<String>,
    pub simulations: Vec<MonteCarloSimulationPoint>,
}

/// Normalize each closed SELL trade PnL by equity immediately before that outcome.
pub fn extract_normalized_trade_returns(
    equity: &[EquityPoint],
    trades: &[Trade],
    initial_capital: f64,
) -> Vec<f64> {
    let mut sorted_equity = equity.to_vec();
    sorted_equity.sort_by_key(|p| p.timestamp);

    let mut fallback_equity = initial_capital;
    let mut returns = Vec::new();
    for trade in trades {
        if trade.action != "SELL" {
            continue;
        }
        let Some(pnl) = trade.pnl else {
            continue;
        };
        let mut pre_trade_equity = fallback_equity;
        if !sorted_equity.is_empty() {
            let idx = sorted_equity.partition_point(|p| p.timestamp < trade.timestamp);
            if idx > 0 {
                pre_trade_equity = sorted_equity[idx - 1].equity;
            }
        }
        if pre_trade_equity <= 0.0 {
            break;
        }
        returns.push(pnl / pre_trade_equity);
        fallback_equity += pnl;
    }
    returns
}

/// Compute compounded equity path statistics from capital-scale-invariant normalized trade returns.
pub fn compute_path_stats(initial_capital: f64, trade_returns: &[f64]) -> MonteCarloPathStats {
    let mut equity = initial_capital;
    let mut peak = initial_capital;
    let mut min_equity = initial_capital;
    let mut max_drawdown = 0.0_f64;

    for &r in trade_returns {
        equity *= 1.0 + r;
        if equity > peak {
            peak = equity;
        }
        if equity < min_equity {
            min_equity = equity;
        }
        let drawdown = if peak != 0.0 {
            (equity - peak) / peak
        } else {
            0.0
        };
        if drawdown < max_drawdown {
            max_drawdown = drawdown;
        }
    }

    MonteCarloPathStats {
        final_equity: equity,
        total_return: if initial_capital != 0.0 {
            (equity - initial_capital) / initial_capital
        } else {
            0.0
        },
        max_drawdown,
        min_equity,
    }
}

pub fn resolve_block_size(requested: Option<usize>, observation_count: usize) -> usize {
    if observation_count <= 1 {
        return 1;
    }
    if let Some(req) = requested {
        return req.max(1).min(observation_count);
    }
    let auto = (observation_count as f64).sqrt().round() as usize;
    auto.max(2).min(observation_count)
}

pub fn sample_trade_returns<R: Rng + ?Sized>(
    trade_returns: &[f64],
    rng: &mut R,
    method: MonteCarloMethod,
    block_size: usize,
) -> Vec<f64> {
    let n = trade_returns.len();
    if n == 0 {
        return Vec::new();
    }
    match method {
        MonteCarloMethod::Shuffle => {
            let mut sampled = trade_returns.to_vec();
            sampled.shuffle(rng);
            sampled
        }
        MonteCarloMethod::MovingBlockBootstrap => {
            let b = block_size.max(1);
            let mut out = Vec::with_capacity(n + b);
            while out.len() < n {
                let start = rng.gen_range(0..n);
                for offset in 0..b {
                    out.push(trade_returns[(start + offset) % n]);
                }
            }
            out.truncate(n);
            out
        }
        MonteCarloMethod::Bootstrap => (0..n)
            .map(|_| trade_returns[rng.gen_range(0..n)])
            .collect(),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_moving_block_monte_carlo(
    strategy_name: impl Into<String>,
    trade_returns: &[f64],
    initial_capital: f64,
    simulation_count: usize,
    random_seed: u64,
    method: MonteCarloMethod,
    requested_block_size: Option<usize>,
    ruin_threshold_pct: f64,
) -> DomainResult<MonteCarloStrategySummary> {
    if trade_returns.is_empty() {
        return Err(DomainError::InvalidInput(
            "Monte Carlo analysis requires at least one closed trade return".into(),
        ));
    }
    if simulation_count == 0 {
        return Err(DomainError::InvalidInput(
            "simulation_count must be at least 1".into(),
        ));
    }

    let mut rng = Pcg64Mcg::new(random_seed as u128);
    let actual = compute_path_stats(initial_capital, trade_returns);
    let block_size = resolve_block_size(requested_block_size, trade_returns.len());

    let mut simulations = Vec::with_capacity(simulation_count);
    let mut final_equities = Vec::with_capacity(simulation_count);
    let mut total_returns = Vec::with_capacity(simulation_count);
    let mut max_drawdowns = Vec::with_capacity(simulation_count);
    let mut min_equities = Vec::with_capacity(simulation_count);

    for sim_num in 1..=simulation_count {
        let sampled = sample_trade_returns(trade_returns, &mut rng, method, block_size);
        let stats = compute_path_stats(initial_capital, &sampled);
        final_equities.push(stats.final_equity);
        total_returns.push(stats.total_return);
        max_drawdowns.push(stats.max_drawdown);
        min_equities.push(stats.min_equity);
        simulations.push(MonteCarloSimulationPoint {
            simulation_number: sim_num,
            final_equity: stats.final_equity,
            total_return: stats.total_return,
            max_drawdown: stats.max_drawdown,
            min_equity: stats.min_equity,
        });
    }

    let ruin_floor = initial_capital * (1.0 - ruin_threshold_pct);
    let loss_probability = final_equities
        .iter()
        .filter(|&&e| e < initial_capital)
        .count() as f64
        / simulation_count as f64;
    let ruin_probability = min_equities.iter().filter(|&&e| e <= ruin_floor).count() as f64
        / simulation_count as f64;
    let worst_drawdown = max_drawdowns
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let worst_final_equity = final_equities
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    let best_final_equity = final_equities
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max);

    let mut warnings = Vec::new();
    if loss_probability >= 0.5 {
        warnings.push("Loss probability is at or above 50% across simulations".into());
    }
    if ruin_probability > 0.0 {
        warnings.push("At least one simulation breached the configured ruin threshold".into());
    }
    if worst_drawdown <= -0.4 {
        warnings.push("Tail drawdowns reached 40% or worse in simulations".into());
    }
    if trade_returns.len() < 30 {
        warnings.push(
            "Fewer than 30 closed trades are available; percentile and probability \
             estimates are statistically fragile."
                .into(),
        );
    }

    Ok(MonteCarloStrategySummary {
        strategy_name: strategy_name.into(),
        trade_count: trade_returns.len(),
        simulation_count,
        method,
        block_size: if method == MonteCarloMethod::MovingBlockBootstrap {
            Some(block_size)
        } else {
            None
        },
        actual_final_equity: actual.final_equity,
        actual_total_return: actual.total_return,
        actual_max_drawdown: actual.max_drawdown,
        loss_probability,
        ruin_probability,
        percentile_05_final_equity: linear_quantile(&final_equities, 0.05),
        median_final_equity: linear_quantile(&final_equities, 0.50),
        percentile_95_final_equity: linear_quantile(&final_equities, 0.95),
        percentile_05_total_return: linear_quantile(&total_returns, 0.05),
        median_total_return: linear_quantile(&total_returns, 0.50),
        percentile_95_total_return: linear_quantile(&total_returns, 0.95),
        percentile_05_max_drawdown: linear_quantile(&max_drawdowns, 0.05),
        median_max_drawdown: linear_quantile(&max_drawdowns, 0.50),
        percentile_95_max_drawdown: linear_quantile(&max_drawdowns, 0.95),
        worst_final_equity,
        best_final_equity,
        warnings,
        simulations,
    })
}

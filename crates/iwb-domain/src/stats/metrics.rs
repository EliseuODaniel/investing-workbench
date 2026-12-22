//! Performance, drawdown, risk-adjusted, and trade-level backtest metrics.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};
use utoipa::ToSchema;

use crate::backtest::{EquityPoint, Trade};

pub const DEFAULT_RISK_FREE_RATE: f64 = 0.05;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PerformanceMetrics {
    pub total_return: f64,
    pub total_return_pct: f64,
    pub cagr: f64,
    pub cagr_pct: f64,
    pub volatility: f64,
    pub max_drawdown: f64,
    pub max_drawdown_pct: f64,
    pub mar_ratio: f64,
    pub sharpe_ratio: f64,
    pub sortino_ratio: f64,
    pub beta: Option<f64>,
    pub alpha: Option<f64>,
    pub return_observations: usize,
    pub return_skewness: f64,
    pub return_kurtosis: f64,
    pub probabilistic_sharpe_ratio: f64,
    pub hit_rate: f64,
    pub win_rate_pct: f64,
    pub avg_trade_pnl: f64,
    pub profit_factor: f64,
    pub total_trades: usize,
    pub buy_trades: usize,
    pub sell_trades: usize,
    pub layer_pnl: BTreeMap<usize, f64>,
    pub total_interest_earned: f64,
}

pub fn calculate_metrics(
    equity: &[EquityPoint],
    trades: &[Trade],
    initial_capital: f64,
    benchmark: Option<&[EquityPoint]>,
    total_interest_earned: f64,
) -> PerformanceMetrics {
    if equity.is_empty() {
        return PerformanceMetrics {
            total_return: 0.0,
            total_return_pct: 0.0,
            cagr: 0.0,
            cagr_pct: 0.0,
            volatility: 0.0,
            max_drawdown: 0.0,
            max_drawdown_pct: 0.0,
            mar_ratio: 0.0,
            sharpe_ratio: 0.0,
            sortino_ratio: 0.0,
            beta: None,
            alpha: None,
            return_observations: 0,
            return_skewness: 0.0,
            return_kurtosis: 3.0,
            probabilistic_sharpe_ratio: 0.5,
            hit_rate: 0.0,
            win_rate_pct: 0.0,
            avg_trade_pnl: 0.0,
            profit_factor: 0.0,
            total_trades: 0,
            buy_trades: 0,
            sell_trades: 0,
            layer_pnl: BTreeMap::new(),
            total_interest_earned,
        };
    }

    let first_eq = equity[0].equity;
    let last_eq = equity[equity.len() - 1].equity;
    let total_return = (last_eq - initial_capital) / initial_capital;

    let days = (equity[equity.len() - 1].timestamp - equity[0].timestamp).num_days() as f64;
    let years = days / 365.25;
    let cagr = if years > 0.0 && first_eq > 0.0 {
        (last_eq / first_eq).powf(1.0 / years) - 1.0
    } else {
        0.0
    };

    let daily_returns: Vec<f64> = equity
        .windows(2)
        .filter_map(|w| {
            if w[0].equity != 0.0 && w[0].equity.is_finite() && w[1].equity.is_finite() {
                Some((w[1].equity - w[0].equity) / w[0].equity)
            } else {
                None
            }
        })
        .collect();

    let ret_std = sample_std(&daily_returns);
    let volatility = if daily_returns.len() > 1 {
        ret_std * 252.0_f64.sqrt()
    } else {
        0.0
    };

    // Drawdown
    let mut peak = f64::NEG_INFINITY;
    let mut max_drawdown = 0.0_f64;
    for pt in equity {
        if pt.equity > peak {
            peak = pt.equity;
        }
        if peak > 0.0 {
            let dd = (pt.equity - peak) / peak;
            if dd < max_drawdown {
                max_drawdown = dd;
            }
        }
    }
    let mar_ratio = if max_drawdown != 0.0 {
        cagr / max_drawdown.abs()
    } else {
        0.0
    };

    // Risk-adjusted metrics
    let return_observations = daily_returns.len();
    let mut return_skewness = 0.0;
    let mut return_kurtosis = 3.0;
    let mut probabilistic_sharpe_ratio = 0.5;
    let ret_mean = if !daily_returns.is_empty() {
        daily_returns.iter().sum::<f64>() / daily_returns.len() as f64
    } else {
        0.0
    };

    let sharpe_ratio = if daily_returns.len() > 1 && ret_std != 0.0 {
        let daily_rf = (1.0 + DEFAULT_RISK_FREE_RATE).powf(1.0 / 252.0) - 1.0;
        let excess_mean = daily_returns.iter().map(|r| r - daily_rf).sum::<f64>()
            / daily_returns.len() as f64;
        let daily_sharpe = excess_mean / ret_std;
        let annual_sharpe = (ret_mean * 252.0 - DEFAULT_RISK_FREE_RATE) / (ret_std * 252.0_f64.sqrt());

        return_skewness = if daily_returns.len() > 2 {
            sample_skewness(&daily_returns)
        } else {
            0.0
        };
        let excess_kurt = if daily_returns.len() > 3 {
            sample_excess_kurtosis(&daily_returns)
        } else {
            0.0
        };
        return_kurtosis = excess_kurt + 3.0;

        let denom_sq = 1.0
            - (return_skewness * daily_sharpe)
            + (((return_kurtosis - 1.0) / 4.0) * daily_sharpe.powi(2));
        if denom_sq > 0.0 && denom_sq.is_finite() {
            let stat =
                daily_sharpe * ((daily_returns.len() - 1) as f64).sqrt() / denom_sq.sqrt();
            let norm = Normal::new(0.0, 1.0).expect("standard normal");
            probabilistic_sharpe_ratio = norm.cdf(stat);
        }
        annual_sharpe
    } else {
        0.0
    };

    let negative_returns: Vec<f64> = daily_returns
        .iter()
        .copied()
        .filter(|&r| r < 0.0)
        .collect();
    let neg_std = sample_std(&negative_returns);
    let sortino_ratio = if !negative_returns.is_empty() && neg_std != 0.0 {
        (ret_mean * 252.0 - DEFAULT_RISK_FREE_RATE) / (neg_std * 252.0_f64.sqrt())
    } else {
        0.0
    };

    // Beta and Alpha against benchmark
    let (beta, alpha) = if let Some(bench) = benchmark.filter(|b| b.len() == equity.len()) {
        let bench_returns: Vec<f64> = bench
            .windows(2)
            .filter_map(|w| {
                if w[0].equity != 0.0 && w[0].equity.is_finite() && w[1].equity.is_finite() {
                    Some((w[1].equity - w[0].equity) / w[0].equity)
                } else {
                    None
                }
            })
            .collect();
        if bench_returns.len() == daily_returns.len() && bench_returns.len() > 10 {
            linear_regression_beta_alpha(&bench_returns, &daily_returns)
                .map(|(b, a)| (Some(b), Some(a * 252.0)))
                .unwrap_or((None, None))
        } else {
            (None, None)
        }
    } else {
        (None, None)
    };

    // Trade statistics
    let total_trades = trades.len();
    let buy_trades = trades.iter().filter(|t| t.action == "BUY").count();
    let sell_trades_vec: Vec<&Trade> = trades.iter().filter(|t| t.action == "SELL").collect();
    let sell_trades = sell_trades_vec.len();

    let (hit_rate, avg_trade_pnl, profit_factor, layer_pnl) = if total_trades == 0 {
        (0.0, 0.0, 0.0, BTreeMap::new())
    } else {
        let mut winning_count = 0usize;
        let mut pnl_sum = 0.0;
        let mut pnl_count = 0usize;
        let mut gross_profit = 0.0;
        let mut gross_loss = 0.0;
        let mut by_layer: BTreeMap<usize, f64> = BTreeMap::new();

        for t in &sell_trades_vec {
            if let Some(pnl) = t.pnl {
                pnl_sum += pnl;
                pnl_count += 1;
                if pnl > 0.0 {
                    winning_count += 1;
                    gross_profit += pnl;
                } else if pnl < 0.0 {
                    gross_loss += pnl.abs();
                }
                if let Some(layer_id) = t.layer {
                    *by_layer.entry(layer_id).or_insert(0.0) += pnl;
                }
            }
        }

        let hr = if sell_trades > 0 {
            winning_count as f64 / sell_trades as f64
        } else {
            0.0
        };
        let avg = if pnl_count > 0 {
            pnl_sum / pnl_count as f64
        } else {
            0.0
        };
        let pf = if gross_loss > 0.0 {
            gross_profit / gross_loss
        } else {
            999.99
        };
        (hr, avg, pf, by_layer)
    };

    PerformanceMetrics {
        total_return,
        total_return_pct: total_return,
        cagr,
        cagr_pct: cagr,
        volatility,
        max_drawdown,
        max_drawdown_pct: max_drawdown,
        mar_ratio,
        sharpe_ratio,
        sortino_ratio,
        beta,
        alpha,
        return_observations,
        return_skewness,
        return_kurtosis,
        probabilistic_sharpe_ratio,
        hit_rate,
        win_rate_pct: hit_rate,
        avg_trade_pnl,
        profit_factor,
        total_trades,
        buy_trades,
        sell_trades,
        layer_pnl,
        total_interest_earned,
    }
}

pub(crate) fn sample_std(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    var.max(0.0).sqrt()
}

/// Unbiased sample skewness matching `pandas.Series.skew()`.
pub(crate) fn sample_skewness(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    if values.len() < 3 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / n;
    let s = sample_std(values);
    if s == 0.0 || !s.is_finite() {
        return 0.0;
    }
    let m3: f64 = values.iter().map(|&x| ((x - mean) / s).powi(3)).sum();
    (n / ((n - 1.0) * (n - 2.0))) * m3
}

/// Unbiased Fisher excess kurtosis matching `pandas.Series.kurt()`.
pub(crate) fn sample_excess_kurtosis(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    if values.len() < 4 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / n;
    let s = sample_std(values);
    if s == 0.0 || !s.is_finite() {
        return 0.0;
    }
    let m4: f64 = values.iter().map(|&x| ((x - mean) / s).powi(4)).sum();
    let term1 = (n * (n + 1.0)) / ((n - 1.0) * (n - 2.0) * (n - 3.0)) * m4;
    let term2 = 3.0 * (n - 1.0).powi(2) / ((n - 2.0) * (n - 3.0));
    term1 - term2
}

fn linear_regression_beta_alpha(x: &[f64], y: &[f64]) -> Option<(f64, f64)> {
    let n = x.len() as f64;
    if x.len() != y.len() || x.len() < 2 {
        return None;
    }
    let mx = x.iter().sum::<f64>() / n;
    let my = y.iter().sum::<f64>() / n;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for (&xi, &yi) in x.iter().zip(y.iter()) {
        let dx = xi - mx;
        sxx += dx * dx;
        sxy += dx * (yi - my);
    }
    if sxx <= 0.0 || !sxx.is_finite() {
        return None;
    }
    let beta = sxy / sxx;
    let alpha = my - beta * mx;
    Some((beta, alpha))
}

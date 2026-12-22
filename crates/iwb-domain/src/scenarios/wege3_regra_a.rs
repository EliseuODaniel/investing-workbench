//! Comparative WEGE3 Regra A scenario (price-ladder variants vs Buy & Hold Notional vs Cash SELIC).

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::backtest::{
    BacktestEngine, BacktestEngineConfig, CashYieldFrequency, CashYieldTiming, EquityPoint,
    MarketBar, Strategy,
};
use crate::error::{DomainError, DomainResult};
use crate::strategies::LongOnlyPriceLadderStrategy;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Wege3VariantSpec {
    pub strategy_id: String,
    pub label: String,
    pub description: String,
    pub initial_investment: f64,
    pub base_order_notional: f64,
    pub buy_grid_step: f64,
    pub sell_grid_step: f64,
    pub buy_size_mode: String,
    pub buy_multiplier: f64,
    pub max_buy_notional: Option<f64>,
    pub sell_notional: f64,
    pub cash_reserve: f64,
}

impl Wege3VariantSpec {
    pub fn build_strategy(&self) -> LongOnlyPriceLadderStrategy {
        let mut s = LongOnlyPriceLadderStrategy::new(
            self.label.clone(),
            self.initial_investment,
            self.base_order_notional,
            self.buy_grid_step,
        );
        s.sell_grid_step = self.sell_grid_step;
        s.buy_size_mode = self.buy_size_mode.clone();
        s.buy_multiplier = self.buy_multiplier;
        s.max_buy_notional = self.max_buy_notional;
        s.sell_notional = self.sell_notional;
        s.cash_reserve = self.cash_reserve;
        s
    }
}

pub fn standard_wege3_variants() -> Vec<Wege3VariantSpec> {
    vec![
        Wege3VariantSpec {
            strategy_id: "regra_a_base".into(),
            label: "Regra A base".into(),
            description: "A regra original: ordens fixas de R$ 1.000 a cada R$ 1,00.".into(),
            initial_investment: 10_000.0,
            base_order_notional: 1000.0,
            buy_grid_step: 1.0,
            sell_grid_step: 1.0,
            buy_size_mode: "fixed".into(),
            buy_multiplier: 1.0,
            max_buy_notional: None,
            sell_notional: 1000.0,
            cash_reserve: 0.0,
        },
        Wege3VariantSpec {
            strategy_id: "saida_mais_larga".into(),
            label: "Grid com saida mais larga".into(),
            description: "Compra no mesmo ritmo da regra base, mas deixa a venda respirar mais \
                antes de reduzir a posicao."
                .into(),
            initial_investment: 10_000.0,
            base_order_notional: 1000.0,
            buy_grid_step: 1.0,
            sell_grid_step: 2.0,
            buy_size_mode: "fixed".into(),
            buy_multiplier: 1.0,
            max_buy_notional: None,
            sell_notional: 1000.0,
            cash_reserve: 0.0,
        },
        Wege3VariantSpec {
            strategy_id: "compras_progressivas".into(),
            label: "Compras progressivas".into(),
            description: "Aumenta a mao nas quedas sucessivas para concentrar caixa nos mergulhos \
                mais profundos."
                .into(),
            initial_investment: 10_000.0,
            base_order_notional: 1000.0,
            buy_grid_step: 1.0,
            sell_grid_step: 1.5,
            buy_size_mode: "progressive".into(),
            buy_multiplier: 1.5,
            max_buy_notional: Some(4000.0),
            sell_notional: 1000.0,
            cash_reserve: 0.0,
        },
        Wege3VariantSpec {
            strategy_id: "progressiva_com_reserva".into(),
            label: "Progressiva com reserva".into(),
            description: "Combina compras progressivas com reserva minima de caixa para evitar \
                ficar seco cedo demais."
                .into(),
            initial_investment: 10_000.0,
            base_order_notional: 1000.0,
            buy_grid_step: 1.0,
            sell_grid_step: 2.0,
            buy_size_mode: "progressive".into(),
            buy_multiplier: 1.5,
            max_buy_notional: Some(3500.0),
            sell_notional: 1000.0,
            cash_reserve: 8000.0,
        },
    ]
}

struct BuyHoldNotionalStrategy {
    notional: f64,
    done: bool,
}

impl Strategy for BuyHoldNotionalStrategy {
    fn name(&self) -> &str {
        "Buy & Hold Notional"
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if self.done {
            return;
        }
        let buy_notional = self.notional.min(engine.state().cash);
        if buy_notional > 0.0 && bar.open > 0.0 {
            let qty = buy_notional / bar.open;
            engine.buy(bar.timestamp, bar.open, qty, Some(1));
        }
        self.done = true;
    }
}

struct CashOnlyStrategy;

impl Strategy for CashOnlyStrategy {
    fn name(&self) -> &str {
        "Cash Only (SELIC)"
    }

    fn on_bar(&mut self, _bar: &MarketBar, _engine: &mut BacktestEngine) {}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Wege3EquityMetrics {
    pub cagr: f64,
    pub volatility: f64,
    pub sharpe: f64,
    pub sortino: f64,
    pub max_drawdown: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Wege3VariantOutcome {
    pub strategy_id: String,
    pub label: String,
    pub final_total: f64,
    pub final_cash: f64,
    pub final_position_value: f64,
    pub final_shares: f64,
    pub absolute_return: f64,
    pub percentage_return: f64,
    pub buy_count: usize,
    pub sell_count: usize,
    pub average_buy_price: f64,
    pub realized_pnl: f64,
    pub unrealized_pnl: f64,
    pub cash_yield_earned: f64,
    pub dividends_received: f64,
    pub metrics: Wege3EquityMetrics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Wege3BenchmarkOutcome {
    pub benchmark_id: String,
    pub label: String,
    pub final_total: f64,
    pub final_cash: f64,
    pub final_position_value: f64,
    pub absolute_return: f64,
    pub percentage_return: f64,
    pub metrics: Wege3EquityMetrics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Wege3ScenarioReport {
    pub asset: String,
    pub initial_cash: f64,
    pub bar_count: usize,
    pub variants: Vec<Wege3VariantOutcome>,
    pub benchmarks: Vec<Wege3BenchmarkOutcome>,
}

pub fn run_wege3_regra_a_scenario(
    bars: &[MarketBar],
    initial_cash: f64,
    selic_rate_annual: f64,
    variants: Option<&[Wege3VariantSpec]>,
) -> DomainResult<Wege3ScenarioReport> {
    if bars.is_empty() {
        return Err(DomainError::InvalidInput(
            "WEGE3 Regra A scenario requires non-empty bars".into(),
        ));
    }

    let last_close = bars[bars.len() - 1].close;
    let default_variants = standard_wege3_variants();
    let specs = variants.unwrap_or(&default_variants);

    let engine_cfg = BacktestEngineConfig {
        initial_cash,
        apply_cash_yield: true,
        selic_rate_annual,
        yield_frequency: CashYieldFrequency::Daily,
        cash_yield_timing: CashYieldTiming::EndOfBar,
        asset: "WEGE3".to_string(),
        timeframe: "1d".to_string(),
        close_positions_at_end: false,
        ..BacktestEngineConfig::default()
    };

    let mut variant_outcomes = Vec::with_capacity(specs.len());
    for spec in specs {
        let mut strat = spec.build_strategy();
        let mut engine = BacktestEngine::new(engine_cfg.clone())?;
        let res = engine.run(bars, &mut strat);
        let buy_count = strat.trade_log.iter().filter(|t| t.action == "BUY").count();
        let sell_count = strat
            .trade_log
            .iter()
            .filter(|t| t.action == "SELL")
            .count();
        let final_pos_val = strat.position_shares * last_close;
        let final_total = res.final_cash + final_pos_val;
        let unrealized = final_pos_val - strat.cost_basis_total;

        variant_outcomes.push(Wege3VariantOutcome {
            strategy_id: spec.strategy_id.clone(),
            label: spec.label.clone(),
            final_total,
            final_cash: res.final_cash,
            final_position_value: final_pos_val,
            final_shares: strat.position_shares,
            absolute_return: final_total - initial_cash,
            percentage_return: (final_total - initial_cash) / initial_cash,
            buy_count,
            sell_count,
            average_buy_price: strat.final_average_price(),
            realized_pnl: strat.realized_pnl,
            unrealized_pnl: unrealized,
            cash_yield_earned: res.total_interest_earned,
            dividends_received: res.total_dividends_received,
            metrics: compute_scenario_metrics(&res.equity, initial_cash),
        });
    }

    let mut benchmarks = Vec::with_capacity(3);
    for (id, label, notional) in [
        ("buy_hold_full", "Buy & Hold 100%", initial_cash),
        ("buy_hold_10k", "Buy & Hold R$ 10k + SELIC", 10_000.0),
    ] {
        let mut strat = BuyHoldNotionalStrategy {
            notional,
            done: false,
        };
        let mut engine = BacktestEngine::new(engine_cfg.clone())?;
        let res = engine.run(bars, &mut strat);
        let final_pos = res.position_quantity * last_close;
        let final_total = res.final_cash + final_pos;
        benchmarks.push(Wege3BenchmarkOutcome {
            benchmark_id: id.into(),
            label: label.into(),
            final_total,
            final_cash: res.final_cash,
            final_position_value: final_pos,
            absolute_return: final_total - initial_cash,
            percentage_return: (final_total - initial_cash) / initial_cash,
            metrics: compute_scenario_metrics(&res.equity, initial_cash),
        });
    }

    {
        let mut strat = CashOnlyStrategy;
        let mut engine = BacktestEngine::new(engine_cfg)?;
        let res = engine.run(bars, &mut strat);
        let final_total = res.final_cash;
        benchmarks.push(Wege3BenchmarkOutcome {
            benchmark_id: "selic_cash".into(),
            label: "100% SELIC (Caixa)".into(),
            final_total,
            final_cash: res.final_cash,
            final_position_value: 0.0,
            absolute_return: final_total - initial_cash,
            percentage_return: (final_total - initial_cash) / initial_cash,
            metrics: compute_scenario_metrics(&res.equity, initial_cash),
        });
    }

    Ok(Wege3ScenarioReport {
        asset: "WEGE3".into(),
        initial_cash,
        bar_count: bars.len(),
        variants: variant_outcomes,
        benchmarks,
    })
}

fn compute_scenario_metrics(equity: &[EquityPoint], initial_cash: f64) -> Wege3EquityMetrics {
    if equity.is_empty() {
        return Wege3EquityMetrics {
            cagr: 0.0,
            volatility: 0.0,
            sharpe: 0.0,
            sortino: 0.0,
            max_drawdown: 0.0,
        };
    }
    let returns: Vec<f64> = equity
        .windows(2)
        .filter_map(|w| {
            if w[0].equity != 0.0 {
                Some((w[1].equity - w[0].equity) / w[0].equity)
            } else {
                None
            }
        })
        .collect();
    let years = (equity.len() as f64 / 252.0).max(1.0 / 252.0);
    let final_total = equity[equity.len() - 1].equity;
    let cagr = if final_total > 0.0 {
        (final_total / initial_cash).powf(1.0 / years) - 1.0
    } else {
        -1.0
    };
    let ret_mean = if !returns.is_empty() {
        returns.iter().sum::<f64>() / returns.len() as f64
    } else {
        0.0
    };
    let ret_std = sample_std(&returns);
    let volatility = if returns.len() > 1 {
        ret_std * 252.0_f64.sqrt()
    } else {
        0.0
    };
    let sharpe = if returns.len() > 1 && ret_std > 0.0 {
        (ret_mean / ret_std) * 252.0_f64.sqrt()
    } else {
        0.0
    };
    let downside: Vec<f64> = returns.iter().copied().filter(|&r| r < 0.0).collect();
    let down_std = sample_std(&downside);
    let sortino = if downside.len() > 1 && down_std > 0.0 {
        (ret_mean / down_std) * 252.0_f64.sqrt()
    } else {
        0.0
    };

    let mut peak = f64::NEG_INFINITY;
    let mut max_dd = 0.0_f64;
    for pt in equity {
        if pt.equity > peak {
            peak = pt.equity;
        }
        if peak > 0.0 {
            let dd = (pt.equity / peak) - 1.0;
            if dd < max_dd {
                max_dd = dd;
            }
        }
    }

    Wege3EquityMetrics {
        cagr,
        volatility,
        sharpe,
        sortino,
        max_drawdown: max_dd,
    }
}

fn sample_std(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    var.max(0.0).sqrt()
}

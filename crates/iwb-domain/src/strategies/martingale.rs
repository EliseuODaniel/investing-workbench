//! Five Martingale-family strategies:
//! - `MartingaleFixedStrategy`
//! - `MartingaleATRStrategy`
//! - `MartingaleVolatilityStrategy`
//! - `MartingaleTrailingTPStrategy`
//! - `MartingaleRiskCapStrategy`

use std::collections::BTreeMap;

use crate::backtest::{
    BacktestEngine, CorporateActionEvent, CorporateActionKind, MarketBar, Strategy, Trade,
    adjust_price_series_for_split, limit_fill_price, resolve_strategy_execution_price,
    stop_fill_price,
};
use crate::execution::OrderSide;

use super::core_strategies::sample_std;

// ---------------------------------------------------------------------------
// 7. Martingale Fixed
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MartingaleFixedStrategy {
    pub base_bet: f64,
    pub multiplier: f64,
    pub drop_step: f64,
    pub take_profit: f64,
    pub max_layers: usize,
    pub slippage: f64,
    pub last_buy_price: Option<f64>,
}

impl Default for MartingaleFixedStrategy {
    fn default() -> Self {
        Self {
            base_bet: 500.0,
            multiplier: 2.0,
            drop_step: 0.10,
            take_profit: 0.15,
            max_layers: 10,
            slippage: 0.0005,
            last_buy_price: None,
        }
    }
}

impl Strategy for MartingaleFixedStrategy {
    fn name(&self) -> &str {
        "Fixed Martingale"
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if engine.state().layers.is_empty() {
            let exec_price =
                resolve_strategy_execution_price(bar.open, OrderSide::Buy, self.slippage, engine);
            if engine.state().cash >= self.base_bet {
                let qty = self.base_bet / exec_price;
                if engine.buy(bar.timestamp, exec_price, qty, None) {
                    self.last_buy_price = Some(bar.open);
                }
            }
            return;
        }

        let Some(last_layer) = engine.state().layers.last().cloned() else {
            return;
        };

        if engine.state().layers.len() < self.max_layers {
            let target_buy = last_layer.entry_price * (1.0 - self.drop_step);
            if bar.low <= target_buy {
                let fill_price = limit_fill_price(OrderSide::Buy, target_buy, bar.open);
                let current_layers = engine.state().layers.len();
                let bet_amount = self.base_bet * self.multiplier.powi(current_layers as i32);
                let exec_price = resolve_strategy_execution_price(
                    fill_price,
                    OrderSide::Buy,
                    self.slippage,
                    engine,
                );
                if engine.state().cash >= bet_amount {
                    let qty = bet_amount / exec_price;
                    if engine.buy(bar.timestamp, exec_price, qty, None) {
                        self.last_buy_price = Some(fill_price);
                    }
                }
                return;
            }
        }

        let target_sell = last_layer.entry_price * (1.0 + self.take_profit);
        if bar.high >= target_sell {
            let fill_price = limit_fill_price(OrderSide::Sell, target_sell, bar.open);
            let exec_price = resolve_strategy_execution_price(
                fill_price,
                OrderSide::Sell,
                self.slippage,
                engine,
            );
            if engine.sell(bar.timestamp, exec_price, last_layer.quantity, last_layer.layer_id) {
                self.last_buy_price = engine.state().layers.last().map(|l| l.entry_price);
            }
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            if let Some(p) = &mut self.last_buy_price {
                *p /= event.value;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 8. Martingale ATR
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MartingaleATRStrategy {
    pub base_bet: f64,
    pub multiplier: f64,
    pub drop_step: f64,
    pub take_profit: f64,
    pub max_layers: usize,
    pub atr_period: usize,
    pub atr_multiplier: f64,
    pub min_drop_step: f64,
    pub max_drop_step: f64,
    pub slippage: f64,
    current_atr: f64,
    last_buy_price: Option<f64>,
    price_history: Vec<f64>,
    high_history: Vec<f64>,
    low_history: Vec<f64>,
}

impl Default for MartingaleATRStrategy {
    fn default() -> Self {
        Self {
            base_bet: 500.0,
            multiplier: 2.0,
            drop_step: 0.10,
            take_profit: 0.15,
            max_layers: 10,
            atr_period: 14,
            atr_multiplier: 2.0,
            min_drop_step: 0.05,
            max_drop_step: 0.25,
            slippage: 0.0005,
            current_atr: 0.0,
            last_buy_price: None,
            price_history: Vec::new(),
            high_history: Vec::new(),
            low_history: Vec::new(),
        }
    }
}

impl MartingaleATRStrategy {
    fn calculate_atr(&self) -> f64 {
        let n = self.high_history.len();
        if n < self.atr_period + 1 {
            return 0.0;
        }
        let alpha = 2.0 / (self.atr_period as f64 + 1.0);
        let mut ewm = self.high_history[0] - self.low_history[0];
        for i in 1..n {
            let tr1 = self.high_history[i] - self.low_history[i];
            let tr2 = (self.high_history[i] - self.price_history[i - 1]).abs();
            let tr3 = (self.low_history[i] - self.price_history[i - 1]).abs();
            let tr = tr1.max(tr2).max(tr3);
            ewm = alpha * tr + (1.0 - alpha) * ewm;
        }
        ewm
    }

    fn get_dynamic_drop_step(&self, current_price: f64) -> f64 {
        if self.current_atr == 0.0 {
            return self.drop_step;
        }
        let atr_pct = (self.current_atr / current_price) * 100.0;
        let adjusted = atr_pct * self.atr_multiplier / 100.0;
        adjusted.clamp(self.min_drop_step, self.max_drop_step)
    }

    fn update_atr(&mut self, bar: &MarketBar) {
        self.price_history.push(bar.close);
        self.high_history.push(bar.high);
        self.low_history.push(bar.low);
        if self.price_history.len() > self.atr_period {
            self.current_atr = self.calculate_atr();
        }
    }
}

impl Strategy for MartingaleATRStrategy {
    fn name(&self) -> &str {
        "ATR Martingale"
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if engine.state().layers.is_empty() {
            let exec_price =
                resolve_strategy_execution_price(bar.open, OrderSide::Buy, self.slippage, engine);
            if engine.state().cash >= self.base_bet {
                let qty = self.base_bet / exec_price;
                if engine.buy(bar.timestamp, exec_price, qty, None) {
                    self.last_buy_price = Some(bar.open);
                }
            }
            self.update_atr(bar);
            return;
        }

        let Some(last_layer) = engine.state().layers.last().cloned() else {
            self.update_atr(bar);
            return;
        };

        if engine.state().layers.len() < self.max_layers {
            let reference_price = self
                .price_history
                .last()
                .copied()
                .unwrap_or(last_layer.entry_price);
            let ref_p = if reference_price == 0.0 {
                last_layer.entry_price
            } else {
                reference_price
            };
            let dynamic_drop = self.get_dynamic_drop_step(ref_p);
            let target_buy = last_layer.entry_price * (1.0 - dynamic_drop);
            if bar.low <= target_buy {
                let fill_price = limit_fill_price(OrderSide::Buy, target_buy, bar.open);
                let current_layers = engine.state().layers.len();
                let mut bet_amount = self.base_bet * self.multiplier.powi(current_layers as i32);
                if self.current_atr > 0.0 {
                    let atr_pct = (self.current_atr / fill_price) * 100.0;
                    let vol_factor = (1.0 - atr_pct / 20.0).max(0.5);
                    bet_amount *= vol_factor;
                }
                let exec_price = resolve_strategy_execution_price(
                    fill_price,
                    OrderSide::Buy,
                    self.slippage,
                    engine,
                );
                if engine.state().cash >= bet_amount {
                    let qty = bet_amount / exec_price;
                    if engine.buy(bar.timestamp, exec_price, qty, None) {
                        self.last_buy_price = Some(fill_price);
                    }
                }
                self.update_atr(bar);
                return;
            }
        }

        let target_sell = last_layer.entry_price * (1.0 + self.take_profit);
        if bar.high >= target_sell {
            let fill_price = limit_fill_price(OrderSide::Sell, target_sell, bar.open);
            let exec_price = resolve_strategy_execution_price(
                fill_price,
                OrderSide::Sell,
                self.slippage,
                engine,
            );
            if engine.sell(bar.timestamp, exec_price, last_layer.quantity, last_layer.layer_id) {
                self.last_buy_price = engine.state().layers.last().map(|l| l.entry_price);
            }
        }

        self.update_atr(bar);
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            adjust_price_series_for_split(&mut self.price_history, event.value);
            adjust_price_series_for_split(&mut self.high_history, event.value);
            adjust_price_series_for_split(&mut self.low_history, event.value);
            self.current_atr /= event.value;
            if let Some(p) = &mut self.last_buy_price {
                *p /= event.value;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 9. Martingale Volatility-Adjusted
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MartingaleVolatilityStrategy {
    pub base_bet: f64,
    pub multiplier: f64,
    pub drop_step: f64,
    pub take_profit: f64,
    pub max_layers: usize,
    pub volatility_period: usize,
    pub vol_multiplier: f64,
    pub atr_period: usize,
    pub slippage: f64,
    last_buy_price: Option<f64>,
    price_history: Vec<f64>,
    current_volatility: f64,
    current_atr: f64,
}

impl Default for MartingaleVolatilityStrategy {
    fn default() -> Self {
        Self {
            base_bet: 500.0,
            multiplier: 2.0,
            drop_step: 0.10,
            take_profit: 0.15,
            max_layers: 10,
            volatility_period: 20,
            vol_multiplier: 1.0,
            atr_period: 14,
            slippage: 0.0005,
            last_buy_price: None,
            price_history: Vec::new(),
            current_volatility: 0.0,
            current_atr: 0.0,
        }
    }
}

impl MartingaleVolatilityStrategy {
    fn update_indicators(&mut self, close: f64) {
        self.price_history.push(close);
        let limit = self.volatility_period.max(self.atr_period) * 2;
        if self.price_history.len() > limit {
            let drain = self.price_history.len() - limit;
            self.price_history.drain(0..drain);
        }

        if self.price_history.len() >= self.volatility_period {
            let recent = &self.price_history[self.price_history.len() - self.volatility_period..];
            let mut returns = Vec::with_capacity(recent.len().saturating_sub(1));
            for i in 1..recent.len() {
                if recent[i - 1] != 0.0 {
                    returns.push((recent[i] - recent[i - 1]) / recent[i - 1]);
                }
            }
            if returns.len() > 1 {
                self.current_volatility = sample_std(&returns) * 252.0_f64.sqrt();
            }
        }

        if self.price_history.len() >= self.atr_period {
            let recent = &self.price_history[self.price_history.len() - self.atr_period..];
            if recent.len() > 1 {
                let sum_diff: f64 = recent.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
                self.current_atr = sum_diff / (recent.len() - 1) as f64;
            }
        }
    }

    fn adjusted_drop_step(&self) -> f64 {
        if self.current_volatility > 0.0 {
            let adj = 1.0 + self.current_volatility * self.vol_multiplier;
            (self.drop_step * adj).min(0.5)
        } else {
            self.drop_step
        }
    }

    fn adjusted_take_profit(&self) -> f64 {
        if self.current_volatility > 0.0 {
            let adj = 1.0 + self.current_volatility * self.vol_multiplier * 0.5;
            (self.take_profit * adj).min(1.0)
        } else {
            self.take_profit
        }
    }

    fn adjusted_bet_size(&self, current_layers: usize) -> f64 {
        let base_size = self.base_bet * self.multiplier.powi(current_layers as i32);
        if self.current_volatility > 0.0 {
            base_size / (1.0 + self.current_volatility * self.vol_multiplier)
        } else {
            base_size
        }
    }
}

impl Strategy for MartingaleVolatilityStrategy {
    fn name(&self) -> &str {
        "Volatility-Adjusted Martingale"
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if engine.state().layers.is_empty() {
            let adjusted_bet = self.adjusted_bet_size(0);
            let exec_price =
                resolve_strategy_execution_price(bar.open, OrderSide::Buy, self.slippage, engine);
            if engine.state().cash >= adjusted_bet {
                let qty = adjusted_bet / exec_price;
                if engine.buy(bar.timestamp, exec_price, qty, None) {
                    self.last_buy_price = Some(bar.open);
                }
            }
            self.update_indicators(bar.close);
            return;
        }

        let Some(last_layer) = engine.state().layers.last().cloned() else {
            self.update_indicators(bar.close);
            return;
        };

        if engine.state().layers.len() < self.max_layers {
            let drop = self.adjusted_drop_step();
            let target_buy = last_layer.entry_price * (1.0 - drop);
            if bar.low <= target_buy {
                let adjusted_bet = self.adjusted_bet_size(engine.state().layers.len());
                let fill_price = limit_fill_price(OrderSide::Buy, target_buy, bar.open);
                let exec_price = resolve_strategy_execution_price(
                    fill_price,
                    OrderSide::Buy,
                    self.slippage,
                    engine,
                );
                if engine.state().cash >= adjusted_bet {
                    let qty = adjusted_bet / exec_price;
                    if engine.buy(bar.timestamp, exec_price, qty, None) {
                        self.last_buy_price = Some(fill_price);
                    }
                }
                self.update_indicators(bar.close);
                return;
            }
        }

        let tp = self.adjusted_take_profit();
        let target_sell = last_layer.entry_price * (1.0 + tp);
        if bar.high >= target_sell {
            let fill_price = limit_fill_price(OrderSide::Sell, target_sell, bar.open);
            let exec_price = resolve_strategy_execution_price(
                fill_price,
                OrderSide::Sell,
                self.slippage,
                engine,
            );
            if engine.sell(bar.timestamp, exec_price, last_layer.quantity, last_layer.layer_id) {
                self.last_buy_price = engine.state().layers.last().map(|l| l.entry_price);
            }
        }

        self.update_indicators(bar.close);
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            adjust_price_series_for_split(&mut self.price_history, event.value);
            self.current_atr /= event.value;
            if let Some(p) = &mut self.last_buy_price {
                *p /= event.value;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 10. Martingale Trailing TP
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MartingaleTrailingTPStrategy {
    pub base_bet: f64,
    pub multiplier: f64,
    pub drop_step: f64,
    pub take_profit: f64,
    pub max_layers: usize,
    pub trailing_percent: f64,
    pub slippage: f64,
    last_buy_price: Option<f64>,
    layer_trailing_stops: BTreeMap<usize, f64>,
}

impl Default for MartingaleTrailingTPStrategy {
    fn default() -> Self {
        Self {
            base_bet: 500.0,
            multiplier: 2.0,
            drop_step: 0.10,
            take_profit: 0.15,
            max_layers: 10,
            trailing_percent: 0.05,
            slippage: 0.0005,
            last_buy_price: None,
            layer_trailing_stops: BTreeMap::new(),
        }
    }
}

impl Strategy for MartingaleTrailingTPStrategy {
    fn name(&self) -> &str {
        "Trailing TP Martingale"
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if engine.state().layers.is_empty() {
            let exec_price =
                resolve_strategy_execution_price(bar.open, OrderSide::Buy, self.slippage, engine);
            if engine.state().cash >= self.base_bet {
                let qty = self.base_bet / exec_price;
                if engine.buy(bar.timestamp, exec_price, qty, None) {
                    self.last_buy_price = Some(bar.open);
                }
            }
            return;
        }

        // Check existing trailing stops (LIFO) before today's high updates them
        let layers_rev: Vec<_> = engine.state().layers.iter().rev().cloned().collect();
        for layer in layers_rev {
            if let Some(&trailing_stop) = self.layer_trailing_stops.get(&layer.layer_id) {
                if bar.low <= trailing_stop {
                    let raw_fill = stop_fill_price(OrderSide::Sell, trailing_stop, bar.open);
                    let exec_price = resolve_strategy_execution_price(
                        raw_fill,
                        OrderSide::Sell,
                        self.slippage,
                        engine,
                    );
                    if engine.sell(bar.timestamp, exec_price, layer.quantity, layer.layer_id) {
                        self.last_buy_price = engine.state().layers.last().map(|l| l.entry_price);
                    }
                    self.layer_trailing_stops.remove(&layer.layer_id);
                    return;
                }
            }
        }

        // Update trailing stops using today's high (eligible starting next bar)
        for layer in &engine.state().layers {
            let activation_price = layer.entry_price * (1.0 + self.take_profit);
            let current_stop = self.layer_trailing_stops.get(&layer.layer_id).copied();
            if current_stop.is_none() && bar.high < activation_price {
                continue;
            }
            let trail_price = bar.high * (1.0 - self.trailing_percent);
            let updated = activation_price
                .max(current_stop.unwrap_or(activation_price))
                .max(trail_price);
            self.layer_trailing_stops.insert(layer.layer_id, updated);
        }

        // Check for layer addition
        if engine.state().layers.len() < self.max_layers {
            if let Some(last_layer) = engine.state().layers.last().cloned() {
                let target_buy = last_layer.entry_price * (1.0 - self.drop_step);
                if bar.low <= target_buy {
                    let fill_price = limit_fill_price(OrderSide::Buy, target_buy, bar.open);
                    let current_layers = engine.state().layers.len();
                    let bet_amount = self.base_bet * self.multiplier.powi(current_layers as i32);
                    let exec_price = resolve_strategy_execution_price(
                        fill_price,
                        OrderSide::Buy,
                        self.slippage,
                        engine,
                    );
                    if engine.state().cash >= bet_amount {
                        let qty = bet_amount / exec_price;
                        if engine.buy(bar.timestamp, exec_price, qty, None) {
                            self.last_buy_price = Some(fill_price);
                        }
                    }
                }
            }
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            if let Some(p) = &mut self.last_buy_price {
                *p /= event.value;
            }
            for stop in self.layer_trailing_stops.values_mut() {
                *stop /= event.value;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 11. Martingale Risk Cap
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct MartingaleRiskCapStrategy {
    pub base_bet: f64,
    pub multiplier: f64,
    pub drop_step: f64,
    pub take_profit: f64,
    pub max_layers: usize,
    pub max_position_pct: f64,
    pub max_total_exposure: f64,
    pub stop_loss_pct: f64,
    pub drawdown_threshold: f64,
    pub position_size_reduction: f64,
    pub emergency_stop: bool,
    pub slippage: f64,
    peak_portfolio_value: f64,
    position_size_reduced: bool,
    emergency_stopped: bool,
    pending_emergency_stop: bool,
    last_buy_price: Option<f64>,
}

impl Default for MartingaleRiskCapStrategy {
    fn default() -> Self {
        Self {
            base_bet: 500.0,
            multiplier: 2.0,
            drop_step: 0.10,
            take_profit: 0.15,
            max_layers: 10,
            max_position_pct: 0.8,
            max_total_exposure: 10_000.0,
            stop_loss_pct: 0.30,
            drawdown_threshold: 0.25,
            position_size_reduction: 0.5,
            emergency_stop: true,
            slippage: 0.0005,
            peak_portfolio_value: 0.0,
            position_size_reduced: false,
            emergency_stopped: false,
            pending_emergency_stop: false,
            last_buy_price: None,
        }
    }
}

impl MartingaleRiskCapStrategy {
    fn calculate_total_exposure(engine: &BacktestEngine, current_price: f64) -> f64 {
        engine.ledger.total_quantity() * current_price
    }

    fn calculate_drawdown(&mut self, current_portfolio_value: f64) -> f64 {
        if self.peak_portfolio_value == 0.0 {
            self.peak_portfolio_value = current_portfolio_value;
            return 0.0;
        }
        if current_portfolio_value > self.peak_portfolio_value {
            self.peak_portfolio_value = current_portfolio_value;
            return 0.0;
        }
        (self.peak_portfolio_value - current_portfolio_value) / self.peak_portfolio_value
    }

    fn should_emergency_stop(&self, engine: &BacktestEngine, current_price: f64) -> bool {
        if !self.emergency_stop || self.emergency_stopped {
            return false;
        }
        let total_invested: f64 = engine
            .state()
            .layers
            .iter()
            .map(|l| l.quantity * l.entry_price)
            .sum();
        if total_invested <= 0.0 {
            return false;
        }
        let current_value = Self::calculate_total_exposure(engine, current_price);
        let total_loss = (total_invested - current_value) / total_invested;
        total_loss >= self.stop_loss_pct
    }

    fn calculate_risk_adjusted_bet(
        &mut self,
        base_bet_amount: f64,
        engine: &BacktestEngine,
        current_price: f64,
    ) -> f64 {
        let mut adjusted = base_bet_amount;
        let current_exposure = Self::calculate_total_exposure(engine, current_price);
        let portfolio_val = engine.state().cash + current_exposure;
        let max_pos_val = portfolio_val * self.max_position_pct;

        if current_exposure >= max_pos_val {
            return 0.0;
        }
        let remaining_cap = max_pos_val - current_exposure;
        if adjusted > remaining_cap {
            adjusted = remaining_cap;
        }
        if current_exposure + adjusted > self.max_total_exposure {
            adjusted = (self.max_total_exposure - current_exposure).max(0.0);
        }

        let dd = self.calculate_drawdown(portfolio_val);
        if dd >= self.drawdown_threshold && !self.position_size_reduced {
            adjusted *= self.position_size_reduction;
            self.position_size_reduced = true;
        }
        adjusted.max(0.0)
    }

    fn record_risk_state(&mut self, close_price: f64, engine: &BacktestEngine) {
        let portfolio_val =
            engine.state().cash + Self::calculate_total_exposure(engine, close_price);
        let _ = self.calculate_drawdown(portfolio_val);
        if self.should_emergency_stop(engine, close_price) {
            self.pending_emergency_stop = true;
        }
    }
}

impl Strategy for MartingaleRiskCapStrategy {
    fn name(&self) -> &str {
        "Risk Cap Martingale"
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if self.pending_emergency_stop {
            self.emergency_stopped = true;
            let exec_price = resolve_strategy_execution_price(
                bar.open,
                OrderSide::Sell,
                self.slippage,
                engine,
            );
            let layers = engine.state().layers.clone();
            for layer in layers {
                engine.sell(bar.timestamp, exec_price, layer.quantity, layer.layer_id);
            }
            engine.state_mut().trades.push(Trade {
                timestamp: bar.timestamp,
                action: "EMERGENCY_STOP".to_string(),
                price: bar.open,
                quantity: 0.0,
                cost: 0.0,
                fee: 0.0,
                pnl: Some(0.0),
                layer: None,
                notional: None,
                cash_after: None,
                position_after: None,
                reference_after: None,
                requested_quantity: None,
                fill_ratio: None,
            });
            self.pending_emergency_stop = false;
            self.record_risk_state(bar.close, engine);
            return;
        }

        if engine.state().layers.is_empty() {
            let exec_price =
                resolve_strategy_execution_price(bar.open, OrderSide::Buy, self.slippage, engine);
            let risk_bet = self.calculate_risk_adjusted_bet(self.base_bet, engine, exec_price);
            if risk_bet > 0.0 && engine.state().cash >= risk_bet {
                let qty = risk_bet / exec_price;
                if engine.buy(bar.timestamp, exec_price, qty, None) {
                    self.last_buy_price = Some(exec_price);
                }
            }
            self.record_risk_state(bar.close, engine);
            return;
        }

        let last_layer = engine.state().layers.last().cloned().unwrap();
        if engine.state().layers.len() < self.max_layers && !self.emergency_stopped {
            let target_buy = last_layer.entry_price * (1.0 - self.drop_step);
            if bar.low <= target_buy {
                let fill_price = limit_fill_price(OrderSide::Buy, target_buy, bar.open);
                let current_layers = engine.state().layers.len();
                let base_amount = self.base_bet * self.multiplier.powi(current_layers as i32);
                let exec_price = resolve_strategy_execution_price(
                    fill_price,
                    OrderSide::Buy,
                    self.slippage,
                    engine,
                );
                let risk_bet = self.calculate_risk_adjusted_bet(base_amount, engine, exec_price);
                if risk_bet > 0.0 && engine.state().cash >= risk_bet {
                    let qty = risk_bet / exec_price;
                    if engine.buy(bar.timestamp, exec_price, qty, None) {
                        self.last_buy_price = Some(exec_price);
                    }
                }
                self.record_risk_state(bar.close, engine);
                return;
            }
        }

        let target_sell = last_layer.entry_price * (1.0 + self.take_profit);
        if bar.high >= target_sell {
            let fill_price = limit_fill_price(OrderSide::Sell, target_sell, bar.open);
            let exec_price = resolve_strategy_execution_price(
                fill_price,
                OrderSide::Sell,
                self.slippage,
                engine,
            );
            if engine.sell(bar.timestamp, exec_price, last_layer.quantity, last_layer.layer_id) {
                self.last_buy_price = engine.state().layers.last().map(|l| l.entry_price);
                if engine.state().layers.is_empty() {
                    self.position_size_reduced = false;
                }
            }
        }

        self.record_risk_state(bar.close, engine);
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            if let Some(p) = &mut self.last_buy_price {
                *p /= event.value;
            }
        }
    }
}

//! Grid / price-ladder strategies:
//! - `AdaptiveCoreGridStrategy`
//! - `LongOnlyPriceLadderStrategy` / `RegraAGridStrategy`

use std::collections::VecDeque;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::backtest::{
    BacktestEngine, CorporateActionEvent, CorporateActionKind, MarketBar, Strategy,
};

// ---------------------------------------------------------------------------
// 12. Adaptive Core Grid
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AdaptiveCoreGridStrategy {
    pub core_notional: f64,
    pub order_notional: f64,
    pub min_step: f64,
    pub atr_period: usize,
    pub atr_multiplier: f64,
    pub max_tactical_notional: f64,
    pub initial_execution_price: String,
    initialized: bool,
    core_layer_id: usize,
    next_layer_id: usize,
    last_trade_price: Option<f64>,
    core_quantity: f64,
    tactical_quantity: f64,
    previous_close: Option<f64>,
    true_ranges: VecDeque<f64>,
}

impl Default for AdaptiveCoreGridStrategy {
    fn default() -> Self {
        Self::new(10_000.0, 1000.0, 1.0, 14, 1.0, 15_000.0, "open")
    }
}

impl AdaptiveCoreGridStrategy {
    pub fn new(
        core_notional: f64,
        order_notional: f64,
        min_step: f64,
        atr_period: usize,
        atr_multiplier: f64,
        max_tactical_notional: f64,
        initial_execution_price: impl Into<String>,
    ) -> Self {
        Self {
            core_notional,
            order_notional,
            min_step,
            atr_period,
            atr_multiplier,
            max_tactical_notional,
            initial_execution_price: initial_execution_price.into(),
            initialized: false,
            core_layer_id: 1,
            next_layer_id: 2,
            last_trade_price: None,
            core_quantity: 0.0,
            tactical_quantity: 0.0,
            previous_close: None,
            true_ranges: VecDeque::with_capacity(atr_period),
        }
    }

    fn current_step(&self) -> f64 {
        if self.true_ranges.is_empty() {
            return self.min_step;
        }
        let atr = self.true_ranges.iter().sum::<f64>() / self.true_ranges.len() as f64;
        self.min_step.max(atr * self.atr_multiplier)
    }

    fn update_atr(&mut self, high: f64, low: f64, close: f64) {
        let tr = match self.previous_close {
            None => high - low,
            Some(prev) => (high - low).max((high - prev).abs()).max((low - prev).abs()),
        };
        if self.true_ranges.len() == self.atr_period && self.atr_period > 0 {
            self.true_ranges.pop_front();
        }
        if self.atr_period > 0 {
            self.true_ranges.push_back(tr);
        }
        self.previous_close = Some(close);
    }

    fn process_segment(
        &mut self,
        timestamp: DateTime<Utc>,
        start_price: f64,
        end_price: f64,
        step: f64,
        engine: &mut BacktestEngine,
    ) {
        if self.last_trade_price.is_none() || (end_price - start_price).abs() < 1e-12 {
            return;
        }
        if end_price > start_price {
            while let Some(last) = self.last_trade_price {
                let next_level = last + step;
                if next_level > end_price + 1e-12 {
                    break;
                }
                if !self.sell_tactical(timestamp, next_level, engine) {
                    break;
                }
            }
            return;
        }
        while let Some(last) = self.last_trade_price {
            let next_level = last - step;
            if next_level < end_price - 1e-12 {
                break;
            }
            if !self.buy_tactical(timestamp, next_level, engine) {
                break;
            }
        }
    }

    fn buy_tactical(&mut self, timestamp: DateTime<Utc>, price: f64, engine: &mut BacktestEngine) -> bool {
        if engine.state().cash + 1e-9 < self.order_notional {
            return false;
        }
        let projected = (self.tactical_quantity * price) + self.order_notional;
        if projected > self.max_tactical_notional + 1e-9 {
            return false;
        }
        let qty = self.order_notional / price;
        let layer_id = self.next_layer_id;
        if !engine.buy(timestamp, price, qty, Some(layer_id)) {
            return false;
        }
        self.next_layer_id += 1;
        self.tactical_quantity += qty;
        self.last_trade_price = Some(price);
        true
    }

    fn sell_tactical(&mut self, timestamp: DateTime<Utc>, price: f64, engine: &mut BacktestEngine) -> bool {
        if self.tactical_quantity <= 1e-12 {
            return false;
        }
        let available_notional = self.tactical_quantity * price;
        let sell_notional = self.order_notional.min(available_notional);
        let sell_qty = sell_notional / price;
        if sell_qty <= 1e-12 {
            return false;
        }
        let mut remaining = sell_qty;
        let tactical_layers: Vec<_> = engine
            .state()
            .layers
            .iter()
            .rev()
            .filter(|l| l.layer_id != self.core_layer_id)
            .cloned()
            .collect();
        for layer in tactical_layers {
            if remaining <= 1e-12 {
                break;
            }
            let qty_to_sell = layer.quantity.min(remaining);
            if qty_to_sell <= 1e-12 {
                continue;
            }
            if !engine.sell(timestamp, price, qty_to_sell, layer.layer_id) {
                return false;
            }
            remaining -= qty_to_sell;
        }
        if remaining > 1e-9 {
            return false;
        }
        self.tactical_quantity -= sell_qty;
        if self.tactical_quantity < 1e-9 {
            self.tactical_quantity = 0.0;
        }
        self.last_trade_price = Some(price);
        true
    }
}

impl Strategy for AdaptiveCoreGridStrategy {
    fn name(&self) -> &str {
        "Adaptive Core Grid"
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        let step = self.current_step();

        if !self.initialized {
            let exec_price = if self.initial_execution_price == "open" {
                bar.open
            } else {
                bar.close
            };
            let buy_qty = self.core_notional / exec_price;
            if engine.buy(bar.timestamp, exec_price, buy_qty, Some(self.core_layer_id)) {
                self.core_quantity = buy_qty;
                self.last_trade_price = Some(exec_price);
                self.initialized = true;
            }
        }

        if let Some(last) = self.last_trade_price {
            self.process_segment(bar.timestamp, last, bar.open, step, engine);
            let path = intrabar_path(bar.open, bar.high, bar.low, bar.close);
            let mut current = bar.open;
            for &next in &path[1..] {
                self.process_segment(bar.timestamp, current, next, step, engine);
                current = next;
            }
        }

        self.update_atr(bar.high, bar.low, bar.close);
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind != CorporateActionKind::StockSplit || event.value <= 0.0 {
            return;
        }
        if let Some(p) = &mut self.last_trade_price {
            *p /= event.value;
        }
        if let Some(prev) = &mut self.previous_close {
            *prev /= event.value;
        }
        for tr in &mut self.true_ranges {
            *tr /= event.value;
        }
        self.core_quantity *= event.value;
        self.tactical_quantity *= event.value;
    }
}

// ---------------------------------------------------------------------------
// 13. Regra A Grid / Long-Only Price Ladder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct GridTradeRecord {
    pub timestamp: DateTime<Utc>,
    pub action: String,
    pub price: f64,
    pub notional: f64,
    pub quantity: f64,
    pub cash_after: f64,
    pub position_after: f64,
    pub reference_after: f64,
}

#[derive(Debug, Clone)]
pub struct LongOnlyPriceLadderStrategy {
    pub display_name: String,
    pub initial_investment: f64,
    pub base_order_notional: f64,
    pub buy_grid_step: f64,
    pub sell_grid_step: f64,
    pub initial_execution_price: String,
    pub buy_size_mode: String,
    pub buy_multiplier: f64,
    pub max_buy_notional: Option<f64>,
    pub sell_notional: f64,
    pub cash_reserve: f64,
    pub reset_buy_scale_on_sell: bool,
    pub initialized: bool,
    pub last_trade_price: Option<f64>,
    pub position_shares: f64,
    pub cost_basis_total: f64,
    pub realized_pnl: f64,
    pub trade_log: Vec<GridTradeRecord>,
    next_layer_id: usize,
    consecutive_buy_count: usize,
}

impl Default for LongOnlyPriceLadderStrategy {
    fn default() -> Self {
        Self::new("Regra A Grid", 10_000.0, 1000.0, 1.0)
    }
}

impl LongOnlyPriceLadderStrategy {
    pub fn new(
        name: impl Into<String>,
        initial_investment: f64,
        base_order_notional: f64,
        buy_grid_step: f64,
    ) -> Self {
        Self {
            display_name: name.into(),
            initial_investment,
            base_order_notional,
            buy_grid_step,
            sell_grid_step: buy_grid_step,
            initial_execution_price: "open".to_string(),
            buy_size_mode: "fixed".to_string(),
            buy_multiplier: 1.0,
            max_buy_notional: None,
            sell_notional: base_order_notional,
            cash_reserve: 0.0,
            reset_buy_scale_on_sell: true,
            initialized: false,
            last_trade_price: None,
            position_shares: 0.0,
            cost_basis_total: 0.0,
            realized_pnl: 0.0,
            trade_log: Vec::new(),
            next_layer_id: 1,
            consecutive_buy_count: 0,
        }
    }

    pub fn final_average_price(&self) -> f64 {
        if self.position_shares <= 1e-12 {
            0.0
        } else {
            self.cost_basis_total / self.position_shares
        }
    }

    fn resolve_buy_notional(&self) -> f64 {
        let mut notional = if self.buy_size_mode == "progressive" {
            self.base_order_notional * self.buy_multiplier.powi(self.consecutive_buy_count as i32)
        } else {
            self.base_order_notional
        };
        if let Some(cap) = self.max_buy_notional {
            notional = notional.min(cap);
        }
        notional
    }

    fn process_segment(
        &mut self,
        timestamp: DateTime<Utc>,
        start_price: f64,
        end_price: f64,
        engine: &mut BacktestEngine,
    ) {
        if self.last_trade_price.is_none() || (end_price - start_price).abs() < 1e-12 {
            return;
        }
        if end_price > start_price {
            while let Some(last) = self.last_trade_price {
                let next_level = last + self.sell_grid_step;
                if next_level > end_price + 1e-12 {
                    break;
                }
                if !self.execute_sell(timestamp, next_level, self.sell_notional, engine) {
                    break;
                }
            }
            return;
        }
        while let Some(last) = self.last_trade_price {
            let next_level = last - self.buy_grid_step;
            if next_level < end_price - 1e-12 {
                break;
            }
            let notional = self.resolve_buy_notional();
            if !self.execute_buy(timestamp, next_level, notional, engine, true, true) {
                break;
            }
        }
    }

    fn execute_buy(
        &mut self,
        timestamp: DateTime<Utc>,
        price: f64,
        notional: f64,
        engine: &mut BacktestEngine,
        update_reference: bool,
        count_for_progression: bool,
    ) -> bool {
        let available_budget = (engine.state().cash - self.cash_reserve).max(0.0);
        if notional <= 0.0 || available_budget + 1e-9 < notional {
            return false;
        }
        let qty = notional / price;
        let layer_id = self.next_layer_id;
        if !engine.buy(timestamp, price, qty, Some(layer_id)) {
            return false;
        }
        self.next_layer_id += 1;
        self.position_shares += qty;
        self.cost_basis_total += notional;
        if update_reference {
            self.last_trade_price = Some(price);
        }
        if count_for_progression {
            self.consecutive_buy_count += 1;
        }
        self.trade_log.push(GridTradeRecord {
            timestamp,
            action: "BUY".to_string(),
            price,
            notional,
            quantity: qty,
            cash_after: engine.state().cash,
            position_after: self.position_shares,
            reference_after: self.last_trade_price.unwrap_or(price),
        });
        true
    }

    fn execute_sell(
        &mut self,
        timestamp: DateTime<Utc>,
        price: f64,
        requested_notional: f64,
        engine: &mut BacktestEngine,
    ) -> bool {
        if self.position_shares <= 1e-12 {
            return false;
        }
        let available_notional = self.position_shares * price;
        let sell_notional = requested_notional.min(available_notional);
        let sell_qty = sell_notional / price;
        if sell_qty <= 1e-12 {
            return false;
        }
        let mut remaining = sell_qty;
        let layers: Vec<_> = engine.state().layers.iter().rev().cloned().collect();
        for layer in layers {
            if remaining <= 1e-12 {
                break;
            }
            let qty_to_sell = layer.quantity.min(remaining);
            if qty_to_sell <= 1e-12 {
                continue;
            }
            if !engine.sell(timestamp, price, qty_to_sell, layer.layer_id) {
                return false;
            }
            remaining -= qty_to_sell;
        }
        if remaining > 1e-9 {
            return false;
        }

        let avg_cost = if self.position_shares > 0.0 {
            self.cost_basis_total / self.position_shares
        } else {
            0.0
        };
        let realized_cost = avg_cost * sell_qty;
        self.cost_basis_total -= realized_cost;
        self.position_shares -= sell_qty;
        self.realized_pnl += sell_notional - realized_cost;
        self.last_trade_price = Some(price);
        if self.reset_buy_scale_on_sell {
            self.consecutive_buy_count = 0;
        }
        self.trade_log.push(GridTradeRecord {
            timestamp,
            action: "SELL".to_string(),
            price,
            notional: sell_notional,
            quantity: sell_qty,
            cash_after: engine.state().cash,
            position_after: self.position_shares,
            reference_after: price,
        });
        true
    }
}

impl Strategy for LongOnlyPriceLadderStrategy {
    fn name(&self) -> &str {
        &self.display_name
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if !self.initialized {
            let exec_price = if self.initial_execution_price == "open" {
                bar.open
            } else {
                bar.close
            };
            self.execute_buy(
                bar.timestamp,
                exec_price,
                self.initial_investment,
                engine,
                true,
                false,
            );
            self.initialized = true;
        }

        let Some(last) = self.last_trade_price else {
            return;
        };

        self.process_segment(bar.timestamp, last, bar.open, engine);
        let path = intrabar_path(bar.open, bar.high, bar.low, bar.close);
        let mut current = bar.open;
        for &next in &path[1..] {
            self.process_segment(bar.timestamp, current, next, engine);
            current = next;
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            if let Some(p) = &mut self.last_trade_price {
                *p /= event.value;
            }
            self.position_shares *= event.value;
        }
    }
}

pub type RegraAGridStrategy = LongOnlyPriceLadderStrategy;

fn intrabar_path(open: f64, high: f64, low: f64, close: f64) -> [f64; 4] {
    if close >= open {
        [open, low, high, close]
    } else {
        [open, high, low, close]
    }
}

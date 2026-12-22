//! Non-Martingale and hybrid trading strategies:
//! - `BuyAndHoldStrategy`
//! - `SimpleDCAStrategy`
//! - `DCAHybridStrategy`
//! - `TrendMACrossStrategy`
//! - `MeanReversionStrategy`
//! - `BreakoutStrategy`

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};

use crate::backtest::{
    BacktestEngine, CorporateActionEvent, CorporateActionKind, MarketBar, Strategy,
    adjust_price_series_for_split, limit_fill_price, resolve_strategy_execution_price,
};
use crate::execution::OrderSide;

// ---------------------------------------------------------------------------
// 1. Buy & Hold
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct BuyAndHoldStrategy {
    pub initial_capital: f64,
    pub position_opened: bool,
    pub position_size: f64,
    pub entry_price: f64,
}

impl BuyAndHoldStrategy {
    pub fn new(initial_capital: f64) -> Self {
        Self {
            initial_capital,
            position_opened: false,
            position_size: 0.0,
            entry_price: 0.0,
        }
    }
}

impl Strategy for BuyAndHoldStrategy {
    fn name(&self) -> &str {
        "Buy & Hold"
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if !self.position_opened {
            let entry_price = bar.open;
            let cash_available = engine.state().cash;
            let qty = engine.quantity_for_buy_budget(entry_price, cash_available);
            if qty > 0.0 && engine.buy(bar.timestamp, entry_price, qty, Some(1)) {
                self.position_opened = true;
                self.position_size = qty;
                self.entry_price = entry_price;
            }
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && self.position_opened && event.value > 0.0
        {
            self.position_size *= event.value;
            self.entry_price /= event.value;
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Simple DCA
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SimpleDCAStrategy {
    pub display_name: String,
    pub initial_capital: f64,
    pub dca_amount: f64,
    pub dca_frequency: String,
    pub start_immediately: bool,
    pub last_purchase_date: Option<DateTime<Utc>>,
    pub purchase_count: usize,
    pub total_invested: f64,
    pub total_units: f64,
}

impl SimpleDCAStrategy {
    pub fn new(
        initial_capital: f64,
        dca_amount: f64,
        dca_frequency: impl Into<String>,
        start_immediately: bool,
    ) -> Self {
        let freq = dca_frequency.into();
        let display_name = format!("Simple DCA ({freq})");
        Self {
            display_name,
            initial_capital,
            dca_amount,
            dca_frequency: freq,
            start_immediately,
            last_purchase_date: None,
            purchase_count: 0,
            total_invested: 0.0,
            total_units: 0.0,
        }
    }

    fn should_purchase(&self, current_date: DateTime<Utc>, engine: &BacktestEngine) -> bool {
        if engine.state().cash < self.dca_amount {
            return false;
        }
        if self.start_immediately && self.last_purchase_date.is_none() {
            return true;
        }
        let Some(last) = self.last_purchase_date else {
            return false;
        };
        let days_since_last = (current_date - last).num_days();
        match self.dca_frequency.as_str() {
            "daily" => days_since_last >= 1,
            "weekly" => days_since_last >= 7,
            "monthly" => days_since_last >= 30,
            _ => false,
        }
    }
}

impl Strategy for SimpleDCAStrategy {
    fn name(&self) -> &str {
        &self.display_name
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if self.should_purchase(bar.timestamp, engine) {
            let available_cash = self.dca_amount.min(engine.state().cash);
            if available_cash > 0.0 {
                let qty = engine.quantity_for_buy_budget(bar.open, available_cash);
                if engine.buy(bar.timestamp, bar.open, qty, Some(self.purchase_count + 1)) {
                    self.last_purchase_date = Some(bar.timestamp);
                    self.purchase_count += 1;
                    if let Some(last_trade) = engine.state().trades.last() {
                        self.total_invested += last_trade.cost;
                    }
                    self.total_units += qty;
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
            self.total_units *= event.value;
        }
    }
}

// ---------------------------------------------------------------------------
// 3. DCA Hybrid Martingale
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DCAHybridStrategy {
    pub dca_amount: f64,
    pub dca_frequency: String,
    pub max_layers: usize,
    pub dca_trigger_threshold: f64,
    pub moving_average_period: usize,
    pub base_bet: f64,
    pub multiplier: f64,
    pub drop_step: f64,
    pub take_profit: f64,
    pub slippage: f64,
    last_dca_date: Option<DateTime<Utc>>,
    price_history: Vec<f64>,
    current_ma: f64,
    pending_dca: bool,
}

impl Default for DCAHybridStrategy {
    fn default() -> Self {
        Self {
            dca_amount: 500.0,
            dca_frequency: "weekly".to_string(),
            max_layers: 3,
            dca_trigger_threshold: 0.05,
            moving_average_period: 50,
            base_bet: 500.0,
            multiplier: 2.0,
            drop_step: 0.10,
            take_profit: 0.15,
            slippage: 0.0005,
            last_dca_date: None,
            price_history: Vec::new(),
            current_ma: 0.0,
            pending_dca: false,
        }
    }
}

impl DCAHybridStrategy {
    fn update_moving_average(&mut self, price: f64) {
        self.price_history.push(price);
        let limit = self.moving_average_period * 2;
        if self.price_history.len() > limit {
            let drain_count = self.price_history.len() - limit;
            self.price_history.drain(0..drain_count);
        }
        if self.price_history.len() >= self.moving_average_period {
            let slice =
                &self.price_history[self.price_history.len() - self.moving_average_period..];
            self.current_ma = slice.iter().sum::<f64>() / slice.len() as f64;
        }
    }

    fn should_dca(&self, timestamp: DateTime<Utc>) -> bool {
        let Some(last) = self.last_dca_date else {
            return true;
        };
        let diff = timestamp - last;
        match self.dca_frequency.as_str() {
            "daily" => diff.num_days() >= 1,
            "weekly" => diff.num_days() >= 7,
            "monthly" => diff.num_days() >= 30,
            _ => false,
        }
    }

    fn execute_dca(&mut self, timestamp: DateTime<Utc>, price: f64, engine: &mut BacktestEngine) {
        if engine.state().cash < self.dca_amount {
            return;
        }
        let exec_price =
            resolve_strategy_execution_price(price, OrderSide::Buy, self.slippage, engine);
        let qty = engine.quantity_for_buy_budget(exec_price, self.dca_amount);
        if qty > 0.0 && engine.buy(timestamp, exec_price, qty, None) {
            self.last_dca_date = Some(timestamp);
        }
    }
}

impl Strategy for DCAHybridStrategy {
    fn name(&self) -> &str {
        "DCA Hybrid Martingale"
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        if self.pending_dca {
            self.execute_dca(bar.timestamp, bar.open, engine);
            self.pending_dca = false;
        }

        self.update_moving_average(bar.close);

        if self.should_dca(bar.timestamp) {
            let price_dip = if self.current_ma > 0.0 {
                (self.current_ma - bar.close) / self.current_ma
            } else {
                0.0
            };
            if engine.state().layers.is_empty() {
                self.execute_dca(bar.timestamp, bar.open, engine);
            } else if price_dip >= self.dca_trigger_threshold {
                self.pending_dca = true;
            }
        }

        if let Some(last_layer) = engine.state().layers.last().cloned() {
            if engine.state().layers.len() < self.max_layers {
                let conservative_drop = self.drop_step * 1.5;
                let target_buy = last_layer.entry_price * (1.0 - conservative_drop);
                if bar.low <= target_buy {
                    let fill_price = limit_fill_price(OrderSide::Buy, target_buy, bar.open);
                    let current_layers = engine.state().layers.len();
                    let conservative_mult = self.multiplier * 0.8;
                    let bet_amount = self.base_bet * conservative_mult.powi(current_layers as i32);
                    let exec_price = resolve_strategy_execution_price(
                        fill_price,
                        OrderSide::Buy,
                        self.slippage,
                        engine,
                    );
                    if engine.state().cash >= bet_amount {
                        let qty = bet_amount / exec_price;
                        engine.buy(bar.timestamp, exec_price, qty, None);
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
                engine.sell(bar.timestamp, exec_price, last_layer.quantity, last_layer.layer_id);
            }
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            adjust_price_series_for_split(&mut self.price_history, event.value);
            self.current_ma /= event.value;
        }
    }
}

// ---------------------------------------------------------------------------
// 4. Trend MA Cross
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct TrendMACrossStrategy {
    pub display_name: String,
    pub initial_capital: f64,
    pub short_ma_period: usize,
    pub long_ma_period: usize,
    pub position_size_pct: f64,
    pub min_cash_reserve: f64,
    in_position: bool,
    position_size: f64,
    entry_price: f64,
    price_history: Vec<f64>,
    ma_diffs: Vec<f64>,
    pending_action: Option<OrderSide>,
}

impl TrendMACrossStrategy {
    pub fn new(
        initial_capital: f64,
        short_ma_period: usize,
        long_ma_period: usize,
        position_size_pct: f64,
        min_cash_reserve: f64,
    ) -> Self {
        let display_name = format!("MA Cross ({short_ma_period}/{long_ma_period})");
        Self {
            display_name,
            initial_capital,
            short_ma_period,
            long_ma_period,
            position_size_pct,
            min_cash_reserve,
            in_position: false,
            position_size: 0.0,
            entry_price: 0.0,
            price_history: Vec::new(),
            ma_diffs: Vec::new(),
            pending_action: None,
        }
    }

    fn execute_pending(&mut self, timestamp: DateTime<Utc>, open_price: f64, engine: &mut BacktestEngine) {
        match self.pending_action.take() {
            Some(OrderSide::Buy) => {
                let available_cash = (engine.state().cash - self.min_cash_reserve).max(0.0);
                let cash_to_use = available_cash * self.position_size_pct;
                if cash_to_use > 0.0 {
                    let qty = engine.quantity_for_buy_budget(open_price, cash_to_use);
                    if engine.buy(timestamp, open_price, qty, Some(1)) {
                        self.in_position = true;
                        self.position_size = qty;
                        self.entry_price = open_price;
                    }
                }
            }
            Some(OrderSide::Sell)
                if self.position_size > 0.0
                    && engine.sell(timestamp, open_price, self.position_size, 1) =>
            {
                self.in_position = false;
                self.position_size = 0.0;
            }
            Some(OrderSide::Sell) | None => {}
        }
    }
}

impl Strategy for TrendMACrossStrategy {
    fn name(&self) -> &str {
        &self.display_name
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        self.execute_pending(bar.timestamp, bar.open, engine);

        self.price_history.push(bar.close);
        if self.price_history.len() < self.long_ma_period {
            return;
        }

        let len = self.price_history.len();
        let short_ma = self.price_history[len - self.short_ma_period..]
            .iter()
            .sum::<f64>()
            / self.short_ma_period as f64;
        let long_ma = self.price_history[len - self.long_ma_period..]
            .iter()
            .sum::<f64>()
            / self.long_ma_period as f64;
        let ma_diff = short_ma - long_ma;
        self.ma_diffs.push(ma_diff);

        let prev_ma_diff = if self.ma_diffs.len() >= 2 {
            self.ma_diffs[self.ma_diffs.len() - 2]
        } else {
            0.0
        };

        if !self.in_position {
            if prev_ma_diff <= 0.0 && ma_diff > 0.0 {
                self.pending_action = Some(OrderSide::Buy);
            }
        } else if prev_ma_diff >= 0.0 && ma_diff < 0.0 {
            self.pending_action = Some(OrderSide::Sell);
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind == CorporateActionKind::StockSplit && event.value > 0.0 {
            adjust_price_series_for_split(&mut self.price_history, event.value);
            adjust_price_series_for_split(&mut self.ma_diffs, event.value);
            if self.in_position {
                self.position_size *= event.value;
                self.entry_price /= event.value;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Mean Reversion
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct MeanReversionPosition {
    entry_price: f64,
    quantity: f64,
    profit_target: f64,
    entry_level: f64,
    mean_level: f64,
    layer: usize,
}

#[derive(Debug, Clone)]
struct MeanReversionPendingEntry {
    signal_price: f64,
    entry_level: f64,
    mean_level: f64,
    position_boost: f64,
}

#[derive(Debug, Clone)]
pub struct MeanReversionStrategy {
    pub display_name: String,
    pub initial_capital: f64,
    pub ma_period: usize,
    pub use_bollinger: bool,
    pub bb_std_dev: f64,
    pub entry_threshold: f64,
    pub profit_target: f64,
    pub position_size_pct: f64,
    pub min_cash_reserve: f64,
    pub max_positions: usize,
    pub slippage: f64,
    price_history: Vec<f64>,
    positions: Vec<MeanReversionPosition>,
    pending_entry: Option<MeanReversionPendingEntry>,
    pending_exit_layers: BTreeSet<usize>,
}

impl Default for MeanReversionStrategy {
    fn default() -> Self {
        Self::new(30_000.0, 20, false, 2.0, 0.05, 0.03, 0.3, 1000.0, 3, 0.0005)
    }
}

impl MeanReversionStrategy {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        initial_capital: f64,
        ma_period: usize,
        use_bollinger: bool,
        bb_std_dev: f64,
        entry_threshold: f64,
        profit_target: f64,
        position_size_pct: f64,
        min_cash_reserve: f64,
        max_positions: usize,
        slippage: f64,
    ) -> Self {
        let mode = if use_bollinger { "BB" } else { "MA" };
        let display_name = format!("Mean Reversion ({ma_period}d {mode})");
        Self {
            display_name,
            initial_capital,
            ma_period,
            use_bollinger,
            bb_std_dev,
            entry_threshold,
            profit_target,
            position_size_pct,
            min_cash_reserve,
            max_positions,
            slippage,
            price_history: Vec::new(),
            positions: Vec::new(),
            pending_entry: None,
            pending_exit_layers: BTreeSet::new(),
        }
    }

    fn execute_pending_orders(
        &mut self,
        timestamp: DateTime<Utc>,
        open_price: f64,
        engine: &mut BacktestEngine,
    ) {
        if !self.pending_exit_layers.is_empty() {
            let mut remaining = Vec::with_capacity(self.positions.len());
            for pos in self.positions.drain(..) {
                if !self.pending_exit_layers.contains(&pos.layer) {
                    remaining.push(pos);
                    continue;
                }
                let exec_price = resolve_strategy_execution_price(
                    open_price,
                    OrderSide::Sell,
                    self.slippage,
                    engine,
                );
                if !engine.sell(timestamp, exec_price, pos.quantity, pos.layer) {
                    remaining.push(pos);
                }
            }
            self.positions = remaining;
            self.pending_exit_layers.clear();
        }

        let Some(signal) = self.pending_entry.take() else {
            return;
        };
        if self.positions.len() >= self.max_positions {
            return;
        }

        let available_cash = (engine.state().cash - self.min_cash_reserve).max(0.0);
        let cash_to_use = available_cash * self.position_size_pct * signal.position_boost;
        let exec_price =
            resolve_strategy_execution_price(open_price, OrderSide::Buy, self.slippage, engine);
        let qty = engine.quantity_for_buy_budget(exec_price, cash_to_use);
        let layer_id = self.positions.iter().map(|p| p.layer).max().unwrap_or(0) + 1;
        if qty <= 0.0 || !engine.buy(timestamp, exec_price, qty, Some(layer_id)) {
            return;
        }
        let target = if self.use_bollinger {
            signal.mean_level
        } else {
            signal.mean_level * (1.0 + self.profit_target)
        };
        self.positions.push(MeanReversionPosition {
            entry_price: exec_price,
            quantity: qty,
            profit_target: target,
            entry_level: signal.entry_level,
            mean_level: signal.mean_level,
            layer: layer_id,
        });
    }
}

impl Strategy for MeanReversionStrategy {
    fn name(&self) -> &str {
        &self.display_name
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        self.execute_pending_orders(bar.timestamp, bar.open, engine);
        self.price_history.push(bar.close);
        if self.price_history.len() < self.ma_period {
            return;
        }

        let slice = &self.price_history[self.price_history.len() - self.ma_period..];
        let sma = slice.iter().sum::<f64>() / slice.len() as f64;
        let std_dev = sample_std(slice);

        let (lower_band, mean_level) = if self.use_bollinger {
            let lb = sma - self.bb_std_dev * std_dev;
            (lb, lb)
        } else {
            (sma * (1.0 - self.entry_threshold), sma)
        };

        for pos in &self.positions {
            if bar.close >= pos.profit_target {
                self.pending_exit_layers.insert(pos.layer);
            }
        }

        if self.pending_entry.is_none() && self.positions.len() < self.max_positions {
            let available_cash = (engine.state().cash - self.min_cash_reserve).max(0.0);
            if available_cash > 0.0 && bar.close < lower_band {
                let deviation_pct = (lower_band - bar.close) / lower_band;
                let position_boost = (1.0 + deviation_pct).min(1.5);
                self.pending_entry = Some(MeanReversionPendingEntry {
                    signal_price: bar.close,
                    entry_level: lower_band,
                    mean_level,
                    position_boost,
                });
            }
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind != CorporateActionKind::StockSplit || event.value <= 0.0 {
            return;
        }
        adjust_price_series_for_split(&mut self.price_history, event.value);
        if let Some(pending) = &mut self.pending_entry {
            pending.signal_price /= event.value;
            pending.entry_level /= event.value;
            pending.mean_level /= event.value;
        }
        for pos in &mut self.positions {
            pos.quantity *= event.value;
            pos.entry_price /= event.value;
            pos.profit_target /= event.value;
            pos.entry_level /= event.value;
            pos.mean_level /= event.value;
        }
    }
}

// ---------------------------------------------------------------------------
// 6. Breakout
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct BreakoutPosition {
    entry_price: f64,
    quantity: f64,
    stop_loss: f64,
    highest_price: f64,
    layer: usize,
}

#[derive(Debug, Clone)]
pub struct BreakoutStrategy {
    pub display_name: String,
    pub initial_capital: f64,
    pub lookback_period: usize,
    pub breakout_threshold: f64,
    pub trailing_stop_pct: f64,
    pub position_size_pct: f64,
    pub min_cash_reserve: f64,
    pub max_positions: usize,
    pub slippage: f64,
    price_history: Vec<f64>,
    highs: Vec<f64>,
    lows: Vec<f64>,
    positions: Vec<BreakoutPosition>,
    pending_entry: bool,
    pending_exit_layers: BTreeSet<usize>,
}

impl Default for BreakoutStrategy {
    fn default() -> Self {
        Self::new(30_000.0, 20, 0.001, 0.05, 0.5, 1000.0, 1, 0.0005)
    }
}

impl BreakoutStrategy {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        initial_capital: f64,
        lookback_period: usize,
        breakout_threshold: f64,
        trailing_stop_pct: f64,
        position_size_pct: f64,
        min_cash_reserve: f64,
        max_positions: usize,
        slippage: f64,
    ) -> Self {
        let display_name = format!("Breakout ({lookback_period}d)");
        Self {
            display_name,
            initial_capital,
            lookback_period,
            breakout_threshold,
            trailing_stop_pct,
            position_size_pct,
            min_cash_reserve,
            max_positions,
            slippage,
            price_history: Vec::new(),
            highs: Vec::new(),
            lows: Vec::new(),
            positions: Vec::new(),
            pending_entry: false,
            pending_exit_layers: BTreeSet::new(),
        }
    }

    fn execute_pending_orders(
        &mut self,
        timestamp: DateTime<Utc>,
        open_price: f64,
        engine: &mut BacktestEngine,
    ) {
        if !self.pending_exit_layers.is_empty() {
            let mut remaining = Vec::with_capacity(self.positions.len());
            for pos in self.positions.drain(..) {
                if !self.pending_exit_layers.contains(&pos.layer) {
                    remaining.push(pos);
                    continue;
                }
                let exec_price = resolve_strategy_execution_price(
                    open_price,
                    OrderSide::Sell,
                    self.slippage,
                    engine,
                );
                if !engine.sell(timestamp, exec_price, pos.quantity, pos.layer) {
                    remaining.push(pos);
                }
            }
            self.positions = remaining;
            self.pending_exit_layers.clear();
        }

        if !self.pending_entry || self.positions.len() >= self.max_positions {
            return;
        }
        self.pending_entry = false;

        let available_cash = (engine.state().cash - self.min_cash_reserve).max(0.0);
        let cash_to_use = available_cash * self.position_size_pct;
        let exec_price =
            resolve_strategy_execution_price(open_price, OrderSide::Buy, self.slippage, engine);
        let qty = engine.quantity_for_buy_budget(exec_price, cash_to_use);
        let layer_id = self.positions.iter().map(|p| p.layer).max().unwrap_or(0) + 1;
        if qty <= 0.0 || !engine.buy(timestamp, exec_price, qty, Some(layer_id)) {
            return;
        }
        let stop_loss = exec_price * (1.0 - self.trailing_stop_pct);
        self.positions.push(BreakoutPosition {
            entry_price: exec_price,
            quantity: qty,
            stop_loss,
            highest_price: exec_price,
            layer: layer_id,
        });
    }
}

impl Strategy for BreakoutStrategy {
    fn name(&self) -> &str {
        &self.display_name
    }

    fn strategy_slippage(&self) -> f64 {
        self.slippage
    }

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine) {
        self.execute_pending_orders(bar.timestamp, bar.open, engine);

        if self.price_history.len() < self.lookback_period {
            self.price_history.push(bar.close);
            self.highs.push(bar.high);
            self.lows.push(bar.low);
            return;
        }

        let recent_prices = &self.price_history[self.price_history.len() - self.lookback_period..];
        let recent_highs = &self.highs[self.highs.len() - self.lookback_period..];
        let max_price = recent_prices
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let max_high = recent_highs
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let rolling_high = max_high.max(max_price);

        // Check breakout
        if !self.pending_entry && self.positions.len() < self.max_positions {
            let available_cash = (engine.state().cash - self.min_cash_reserve).max(0.0);
            if available_cash > 0.0 && rolling_high > 0.0 {
                let breakout_pct = (bar.close - rolling_high) / rolling_high;
                if breakout_pct >= self.breakout_threshold {
                    self.pending_entry = true;
                }
            }
        }

        // Update trailing stops
        for pos in &mut self.positions {
            if bar.close > pos.highest_price {
                let new_stop = bar.close * (1.0 - self.trailing_stop_pct);
                if new_stop > pos.stop_loss {
                    pos.stop_loss = new_stop;
                    pos.highest_price = bar.close;
                }
            }
            if bar.close <= pos.stop_loss {
                self.pending_exit_layers.insert(pos.layer);
            }
        }

        self.price_history.push(bar.close);
        self.highs.push(bar.high);
        self.lows.push(bar.low);
        let limit = self.lookback_period * 2;
        if self.price_history.len() > limit {
            let drain = self.price_history.len() - limit;
            self.price_history.drain(0..drain);
        }
        if self.highs.len() > limit {
            let drain = self.highs.len() - limit;
            self.highs.drain(0..drain);
        }
        if self.lows.len() > limit {
            let drain = self.lows.len() - limit;
            self.lows.drain(0..drain);
        }
    }

    fn on_corporate_action(
        &mut self,
        event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
        if event.kind != CorporateActionKind::StockSplit || event.value <= 0.0 {
            return;
        }
        adjust_price_series_for_split(&mut self.price_history, event.value);
        adjust_price_series_for_split(&mut self.highs, event.value);
        adjust_price_series_for_split(&mut self.lows, event.value);
        for pos in &mut self.positions {
            pos.quantity *= event.value;
            pos.entry_price /= event.value;
            pos.stop_loss /= event.value;
            pos.highest_price /= event.value;
        }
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

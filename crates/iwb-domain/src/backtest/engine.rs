//! Causal-execution-v2 backtest engine.

use std::collections::VecDeque;

use chrono::{DateTime, Datelike, Utc};

use crate::error::{DomainError, DomainResult};
use crate::execution::{
    ExecutionCostBreakdown, ExecutionCostContext, ExecutionCostModel, ExecutionCostModelName,
    ExecutionCostParameters, ExecutionLogEvent, ExecutionSummary, OrderFill, OrderSide,
};

use super::ledger::PortfolioLedger;
use super::models::{
    BacktestEngineConfig, BacktestRunResult, BacktestState, CashYieldFrequency, CashYieldTiming,
    CorporateActionEvent, CorporateActionKind, MarketBar,
};

/// Contract implemented by all trading strategies running on `BacktestEngine`.
pub trait Strategy {
    fn name(&self) -> &str;

    fn on_bar(&mut self, bar: &MarketBar, engine: &mut BacktestEngine);

    fn on_corporate_action(
        &mut self,
        _event: &CorporateActionEvent,
        _engine: &mut BacktestEngine,
    ) {
    }

    /// Strategy-level fallback slippage when engine-level central slippage is zero.
    fn strategy_slippage(&self) -> f64 {
        0.0
    }
}

/// Apply strategy-level slippage only when the engine has no central per-side slippage.
pub fn resolve_strategy_execution_price(
    price: f64,
    side: OrderSide,
    strategy_slippage: f64,
    engine: &BacktestEngine,
) -> f64 {
    let engine_rate = match side {
        OrderSide::Buy => engine.config.buy_slippage,
        OrderSide::Sell => engine.config.sell_slippage,
    };
    if engine_rate > 0.0 {
        return price;
    }
    let direction = match side {
        OrderSide::Buy => 1.0,
        OrderSide::Sell => -1.0,
    };
    price * (1.0 + direction * strategy_slippage)
}

/// Gap-aware conservative OHLC fill for a previously known limit order.
pub fn limit_fill_price(side: OrderSide, limit_price: f64, open_price: f64) -> f64 {
    match side {
        OrderSide::Buy => open_price.min(limit_price),
        OrderSide::Sell => open_price.max(limit_price),
    }
}

/// Gap-aware OHLC fill after a pre-existing stop order is touched.
pub fn stop_fill_price(side: OrderSide, stop_price: f64, open_price: f64) -> f64 {
    match side {
        OrderSide::Sell => open_price.min(stop_price),
        OrderSide::Buy => open_price.max(stop_price),
    }
}

/// Rebase cached pre-split price series onto the post-split price scale.
pub fn adjust_price_series_for_split(values: &mut [f64], split_factor: f64) {
    if split_factor <= 0.0 {
        return;
    }
    for value in values {
        *value /= split_factor;
    }
}

pub struct BacktestEngine {
    pub config: BacktestEngineConfig,
    execution_costs: ExecutionCostModel,
    pub ledger: PortfolioLedger,
    last_yield_month: Option<(u32, i32)>,
    last_yield_day: Option<(i32, u32, u32)>,
    last_market_price: Option<f64>,
    current_bar: Option<MarketBar>,
    bar_volume_limit: Option<f64>,
    bar_volume_used: f64,
    prior_closes: VecDeque<f64>,
    trailing_daily_volatility: Option<f64>,
}

impl BacktestEngine {
    pub fn new(config: BacktestEngineConfig) -> DomainResult<Self> {
        if config.execution_volatility_window < 2 {
            return Err(DomainError::InvalidInput(
                "execution_volatility_window must be at least 2".into(),
            ));
        }
        let execution_costs = ExecutionCostModel::new(ExecutionCostParameters {
            model: config.execution_cost_model,
            buy_slippage: config.buy_slippage,
            sell_slippage: config.sell_slippage,
            spread_bps: config.spread_bps,
            impact_coefficient: config.impact_coefficient,
            impact_fallback_bps: config.impact_fallback_bps,
            max_impact_bps: config.max_impact_bps,
            default_daily_volatility: config.default_daily_volatility,
        })?;
        let ledger = PortfolioLedger::new(config.asset.clone(), config.initial_cash);
        let cap = config.execution_volatility_window + 1;
        Ok(Self {
            config,
            execution_costs,
            ledger,
            last_yield_month: None,
            last_yield_day: None,
            last_market_price: None,
            current_bar: None,
            bar_volume_limit: None,
            bar_volume_used: 0.0,
            prior_closes: VecDeque::with_capacity(cap),
            trailing_daily_volatility: None,
        })
    }

    pub fn state(&self) -> &BacktestState {
        &self.ledger.state
    }

    pub fn state_mut(&mut self) -> &mut BacktestState {
        &mut self.ledger.state
    }

    pub fn run<S: Strategy + ?Sized>(
        &mut self,
        bars: &[MarketBar],
        strategy: &mut S,
    ) -> BacktestRunResult {
        self.ledger.reset();
        self.last_yield_month = None;
        self.last_yield_day = None;
        self.last_market_price = None;
        self.current_bar = None;
        self.bar_volume_limit = None;
        self.bar_volume_used = 0.0;
        self.prior_closes.clear();
        self.trailing_daily_volatility = None;

        if bars.is_empty() {
            return self.build_results();
        }

        for bar in bars {
            self.set_current_bar(bar);
            if self.config.cash_yield_timing == CashYieldTiming::StartOfBar {
                self.apply_cash_yield(bar.timestamp);
            }
            self.apply_corporate_actions(bar, strategy);
            strategy.on_bar(bar, self);
            if self.config.cash_yield_timing == CashYieldTiming::EndOfBar {
                self.apply_cash_yield(bar.timestamp);
            }
            self.record_snapshot(bar.timestamp, bar.close);
            self.update_execution_history(bar.close);
        }

        if self.config.close_positions_at_end {
            if let Some(last_bar) = bars.last() {
                self.close_all_positions(last_bar.timestamp, last_bar.close);
                self.sync_last_snapshot(last_bar.timestamp, last_bar.close);
            }
        }

        self.build_results()
    }

    fn set_current_bar(&mut self, bar: &MarketBar) {
        self.current_bar = Some(bar.clone());
        self.bar_volume_used = 0.0;
        self.bar_volume_limit = self.config.max_volume_participation.map(|part| {
            let clamped = part.clamp(0.0, 1.0);
            bar.volume.max(0.0) * clamped
        });
    }

    fn apply_corporate_actions<S: Strategy + ?Sized>(
        &mut self,
        bar: &MarketBar,
        strategy: &mut S,
    ) {
        if bar.stock_splits > 0.0 {
            self.ledger.apply_stock_split(bar.stock_splits, bar.timestamp);
            let event = CorporateActionEvent {
                kind: CorporateActionKind::StockSplit,
                timestamp: bar.timestamp,
                value: bar.stock_splits,
            };
            strategy.on_corporate_action(&event, self);
        }
        if bar.dividends > 0.0 {
            self.ledger.apply_dividend(bar.dividends, bar.timestamp);
            let event = CorporateActionEvent {
                kind: CorporateActionKind::Dividend,
                timestamp: bar.timestamp,
                value: bar.dividends,
            };
            strategy.on_corporate_action(&event, self);
        }
    }

    fn record_snapshot(&mut self, timestamp: DateTime<Utc>, market_price: f64) {
        self.last_market_price = Some(market_price);
        self.ledger.record_snapshot(timestamp, market_price);
    }

    fn sync_last_snapshot(&mut self, timestamp: DateTime<Utc>, market_price: f64) {
        self.last_market_price = Some(market_price);
        let total_equity = self.ledger.state.cash + self.ledger.total_quantity() * market_price;
        if let Some(last) = self.ledger.state.equity_history.last_mut() {
            if last.timestamp == timestamp {
                last.cash = self.ledger.state.cash;
                last.equity = total_equity;
                if total_equity > self.ledger.state.max_equity {
                    self.ledger.state.max_equity = total_equity;
                }
                return;
            }
        }
        self.ledger.record_snapshot(timestamp, market_price);
    }

    fn apply_cash_yield(&mut self, timestamp: DateTime<Utc>) {
        if !self.config.apply_cash_yield {
            return;
        }
        match self.config.yield_frequency {
            CashYieldFrequency::Daily => self.apply_daily_cash_yield(timestamp),
            CashYieldFrequency::Monthly => self.apply_monthly_cash_yield(timestamp),
        }
    }

    fn apply_monthly_cash_yield(&mut self, timestamp: DateTime<Utc>) {
        let current_month = (timestamp.month(), timestamp.year());
        if self.last_yield_month == Some(current_month) {
            return;
        }
        let month_key = format!("{:04}-{:02}", timestamp.year(), timestamp.month());
        let monthly_rate = self
            .config
            .custom_selic_rates
            .get(&month_key)
            .copied()
            .unwrap_or(self.config.selic_rate_annual / 12.0);
        let interest = self.ledger.state.cash * monthly_rate;
        self.ledger.state.cash += interest;
        self.ledger.state.total_interest_earned += interest;
        self.ledger.state.selic_rates_used.insert(month_key, monthly_rate);
        self.last_yield_month = Some(current_month);
        self.last_yield_day = Some((timestamp.year(), timestamp.month(), timestamp.day()));
    }

    fn apply_daily_cash_yield(&mut self, timestamp: DateTime<Utc>) {
        let current_day = (timestamp.year(), timestamp.month(), timestamp.day());
        if self.last_yield_day == Some(current_day) {
            return;
        }
        let day_key = format!(
            "{:04}-{:02}-{:02}",
            timestamp.year(),
            timestamp.month(),
            timestamp.day()
        );
        let daily_rate = self
            .config
            .custom_selic_rates
            .get(&day_key)
            .copied()
            .unwrap_or_else(|| (1.0 + self.config.selic_rate_annual).powf(1.0 / 252.0) - 1.0);
        let interest = self.ledger.state.cash * daily_rate;
        self.ledger.state.cash += interest;
        self.ledger.state.total_interest_earned += interest;
        self.ledger.state.selic_rates_used.insert(day_key, daily_rate);
        self.last_yield_day = Some(current_day);
        self.last_yield_month = Some((timestamp.month(), timestamp.year()));
    }

    pub fn buy(
        &mut self,
        timestamp: DateTime<Utc>,
        price: f64,
        quantity: f64,
        layer_id: Option<usize>,
    ) -> bool {
        if quantity <= 0.0 || !quantity.is_finite() {
            return false;
        }
        let resolved_layer_id = layer_id.unwrap_or(self.ledger.state.layers.len());
        let order_id = format!("buy-{}-{}", timestamp.to_rfc3339(), resolved_layer_id);

        let fill = self.fill_order(order_id, OrderSide::Buy, timestamp, price, quantity, None);
        let Some(fill) = fill else {
            self.log_execution_event(ExecutionLogEvent {
                timestamp,
                event_type: "buy_rejected".to_string(),
                side: OrderSide::Buy,
                requested_quantity: quantity,
                filled_quantity: 0.0,
                fill_ratio: 0.0,
                requested_price: price,
                fill_price: None,
                fees: 0.0,
                slippage: 0.0,
                base_slippage: 0.0,
                half_spread: 0.0,
                market_impact: 0.0,
                participation_rate: None,
                volatility_used: None,
                impact_fallback_used: false,
                execution_cost_model: self.config.execution_cost_model,
                message: "Order was not executable under current cash or liquidity limits."
                    .to_string(),
            });
            return false;
        };

        self.ledger.apply_buy(&fill, resolved_layer_id);
        self.log_fill_event(&fill, price);
        true
    }

    pub fn sell(
        &mut self,
        timestamp: DateTime<Utc>,
        price: f64,
        quantity: f64,
        layer_id: usize,
    ) -> bool {
        if quantity <= 0.0 || !quantity.is_finite() {
            return false;
        }
        let order_id = format!("sell-{}-{}", timestamp.to_rfc3339(), layer_id);
        let fill = self.fill_order(order_id, OrderSide::Sell, timestamp, price, quantity, None);
        let Some(fill) = fill else {
            self.log_execution_event(ExecutionLogEvent {
                timestamp,
                event_type: "sell_rejected".to_string(),
                side: OrderSide::Sell,
                requested_quantity: quantity,
                filled_quantity: 0.0,
                fill_ratio: 0.0,
                requested_price: price,
                fill_price: None,
                fees: 0.0,
                slippage: 0.0,
                base_slippage: 0.0,
                half_spread: 0.0,
                market_impact: 0.0,
                participation_rate: None,
                volatility_used: None,
                impact_fallback_used: false,
                execution_cost_model: self.config.execution_cost_model,
                message: "Order was not executable under current liquidity limits.".to_string(),
            });
            return false;
        };

        let result = self.ledger.apply_sell(&fill, layer_id);
        if result {
            self.log_fill_event(&fill, price);
        }
        result
    }

    fn fill_order(
        &mut self,
        order_id: String,
        side: OrderSide,
        timestamp: DateTime<Utc>,
        requested_price: f64,
        requested_quantity: f64,
        market_volume: Option<f64>,
    ) -> Option<OrderFill> {
        let executable_quantity =
            self.resolve_executable_quantity(requested_quantity, market_volume);
        if executable_quantity <= 0.0 {
            return None;
        }

        let breakdown = self
            .quote_execution_costs(side, requested_price, executable_quantity, market_volume)
            .ok()?;
        let effective_fill_price = breakdown.fill_price;
        let gross_value = effective_fill_price * executable_quantity;
        let fees = self.calculate_fees(gross_value);

        if side == OrderSide::Buy {
            let total_cost = gross_value + fees;
            if self.ledger.state.cash + 1e-12 < total_cost {
                return None;
            }
        }

        self.consume_bar_liquidity(executable_quantity);

        Some(OrderFill {
            order_id,
            asset: self.config.asset.clone(),
            side,
            quantity: executable_quantity,
            fill_price: effective_fill_price,
            filled_at: timestamp,
            fees,
            slippage: breakdown.total_slippage(),
            requested_quantity: Some(requested_quantity),
            base_slippage: breakdown.base_slippage,
            half_spread: breakdown.half_spread,
            market_impact: breakdown.market_impact,
            participation_rate: breakdown.participation_rate,
            volatility_used: breakdown.volatility_used,
            impact_fallback_used: breakdown.used_fallback,
        })
    }

    fn resolve_executable_quantity(
        &self,
        requested_quantity: f64,
        market_volume: Option<f64>,
    ) -> f64 {
        if requested_quantity <= 0.0 {
            return 0.0;
        }

        let available_quantity = if let (Some(vol), Some(max_part)) =
            (market_volume, self.config.max_volume_participation)
        {
            let cap = vol.max(0.0) * max_part.clamp(0.0, 1.0);
            (cap - self.bar_volume_used).max(0.0)
        } else if let Some(limit) = self.bar_volume_limit {
            (limit - self.bar_volume_used).max(0.0)
        } else {
            return requested_quantity;
        };

        if available_quantity <= 0.0 {
            return 0.0;
        }
        if requested_quantity <= available_quantity {
            return requested_quantity;
        }
        if !self.config.allow_partial_fills {
            return 0.0;
        }
        if available_quantity < self.config.min_fill_quantity {
            return 0.0;
        }
        available_quantity
    }

    fn consume_bar_liquidity(&mut self, quantity: f64) {
        if let Some(limit) = self.bar_volume_limit {
            self.bar_volume_used = (self.bar_volume_used + quantity).min(limit);
        }
    }

    fn quote_execution_costs(
        &self,
        side: OrderSide,
        requested_price: f64,
        quantity: f64,
        market_volume: Option<f64>,
    ) -> DomainResult<ExecutionCostBreakdown> {
        let resolved_volume = market_volume.or_else(|| self.current_bar.as_ref().map(|b| b.volume));
        let mut aggregate_quantity = quantity;
        if resolved_volume.is_some() && self.bar_volume_limit.is_some() {
            aggregate_quantity += self.bar_volume_used;
        }
        self.execution_costs.quote(ExecutionCostContext {
            side,
            reference_price: requested_price,
            quantity: aggregate_quantity,
            market_volume: resolved_volume,
            trailing_volatility: self.trailing_daily_volatility,
        })
    }

    fn resolve_fill_price(&self, side: OrderSide, requested_price: f64, quantity: f64) -> f64 {
        self.quote_execution_costs(side, requested_price, quantity, None)
            .map(|b| b.fill_price)
            .unwrap_or(requested_price)
    }

    fn update_execution_history(&mut self, close: f64) {
        if close <= 0.0 || !close.is_finite() {
            return;
        }
        let cap = self.config.execution_volatility_window + 1;
        if self.prior_closes.len() == cap {
            self.prior_closes.pop_front();
        }
        self.prior_closes.push_back(close);
        if self.prior_closes.len() < 3 {
            self.trailing_daily_volatility = None;
            return;
        }

        let mut returns = Vec::with_capacity(self.prior_closes.len() - 1);
        for i in 1..self.prior_closes.len() {
            let prev = self.prior_closes[i - 1];
            let curr = self.prior_closes[i];
            if prev > 0.0 && curr > 0.0 {
                returns.push((curr / prev).ln());
            }
        }
        if returns.len() < 2 {
            self.trailing_daily_volatility = None;
            return;
        }
        let mean = returns.iter().sum::<f64>() / returns.len() as f64;
        let variance = returns.iter().map(|r| (r - mean).powi(2)).sum::<f64>()
            / (returns.len() - 1) as f64;
        self.trailing_daily_volatility = Some(variance.max(0.0).sqrt());
    }

    fn calculate_fees(&self, gross_value: f64) -> f64 {
        if gross_value <= 0.0 {
            return 0.0;
        }
        gross_value * self.config.fee_rate + self.config.fixed_fee
    }

    pub fn estimate_buy_total_cost(&self, requested_price: f64, quantity: f64) -> f64 {
        let fill_price = self.resolve_fill_price(OrderSide::Buy, requested_price, quantity);
        let gross_value = fill_price * quantity;
        gross_value + self.calculate_fees(gross_value)
    }

    pub fn estimate_sell_net_proceeds(&self, requested_price: f64, quantity: f64) -> f64 {
        let fill_price = self.resolve_fill_price(OrderSide::Sell, requested_price, quantity);
        let gross_value = fill_price * quantity;
        gross_value - self.calculate_fees(gross_value)
    }

    pub fn quantity_for_buy_budget(&self, requested_price: f64, budget: f64) -> f64 {
        if budget <= 0.0 || requested_price <= 0.0 {
            return 0.0;
        }
        let safety_margin = (1e-9_f64).max(budget * 1e-12);
        let usable_budget = (budget - self.config.fixed_fee - safety_margin).max(0.0);
        if usable_budget <= 0.0 {
            return 0.0;
        }

        if self.config.execution_cost_model == ExecutionCostModelName::Fixed {
            let fill_price = self.resolve_fill_price(OrderSide::Buy, requested_price, 0.0);
            let denom = fill_price * (1.0 + self.config.fee_rate);
            return if denom > 0.0 { usable_budget / denom } else { 0.0 };
        }

        let mut lower = 0.0;
        let mut upper = usable_budget / requested_price;
        for _ in 0..60 {
            let candidate = (lower + upper) / 2.0;
            let fill_price = self.resolve_fill_price(OrderSide::Buy, requested_price, candidate);
            let total = fill_price * candidate * (1.0 + self.config.fee_rate);
            if total <= usable_budget {
                lower = candidate;
            } else {
                upper = candidate;
            }
        }
        lower
    }

    fn close_all_positions(&mut self, timestamp: DateTime<Utc>, price: f64) {
        let layers_to_close = self.ledger.state.layers.clone();
        for layer in layers_to_close.into_iter().rev() {
            if layer.quantity > 0.0 {
                self.sell(timestamp, price, layer.quantity, layer.layer_id);
            }
        }
    }

    fn log_fill_event(&mut self, fill: &OrderFill, requested_price: f64) {
        let requested_quantity = fill.requested_quantity.unwrap_or(fill.quantity);
        let (event_type, message) = if fill.quantity + 1e-12 < requested_quantity {
            (
                "partial_fill".to_string(),
                "Order partially filled due to liquidity limits.".to_string(),
            )
        } else {
            ("fill".to_string(), "Order filled in full.".to_string())
        };
        let fill_ratio = if requested_quantity > 0.0 {
            fill.quantity / requested_quantity
        } else {
            0.0
        };
        self.log_execution_event(ExecutionLogEvent {
            timestamp: fill.filled_at,
            event_type,
            side: fill.side,
            requested_quantity,
            filled_quantity: fill.quantity,
            fill_ratio,
            requested_price,
            fill_price: Some(fill.fill_price),
            fees: fill.fees,
            slippage: fill.slippage,
            base_slippage: fill.base_slippage,
            half_spread: fill.half_spread,
            market_impact: fill.market_impact,
            participation_rate: fill.participation_rate,
            volatility_used: fill.volatility_used,
            impact_fallback_used: fill.impact_fallback_used,
            execution_cost_model: self.config.execution_cost_model,
            message,
        });
    }

    fn log_execution_event(&mut self, event: ExecutionLogEvent) {
        self.ledger.state.execution_log.push(event);
    }

    fn build_execution_summary(&self) -> ExecutionSummary {
        let events = &self.ledger.state.execution_log;
        let fill_count = events.iter().filter(|e| e.event_type == "fill").count();
        let partial_fill_count = events
            .iter()
            .filter(|e| e.event_type == "partial_fill")
            .count();
        let rejected_buy_count = events
            .iter()
            .filter(|e| e.event_type == "buy_rejected")
            .count();
        let rejected_sell_count = events
            .iter()
            .filter(|e| e.event_type == "sell_rejected")
            .count();
        let requested_quantity_total = events.iter().map(|e| e.requested_quantity).sum();
        let filled_quantity_total = events.iter().map(|e| e.filled_quantity).sum();
        let base_slippage_cost_total = events
            .iter()
            .map(|e| e.base_slippage * e.filled_quantity)
            .sum();
        let spread_cost_total = events
            .iter()
            .map(|e| e.half_spread * e.filled_quantity)
            .sum();
        let market_impact_cost_total = events
            .iter()
            .map(|e| e.market_impact * e.filled_quantity)
            .sum();
        let impact_fallback_count = events.iter().filter(|e| e.impact_fallback_used).count();

        ExecutionSummary {
            fill_count,
            partial_fill_count,
            rejected_buy_count,
            rejected_sell_count,
            rejected_order_count: rejected_buy_count + rejected_sell_count,
            liquidity_constrained: partial_fill_count > 0
                || rejected_sell_count > 0
                || rejected_buy_count > 0,
            requested_quantity_total,
            filled_quantity_total,
            execution_cost_model: self.config.execution_cost_model,
            base_slippage_cost_total,
            spread_cost_total,
            market_impact_cost_total,
            impact_fallback_count,
        }
    }

    fn build_execution_warnings(&self, summary: &ExecutionSummary) -> Vec<String> {
        let mut warnings = Vec::new();
        if summary.partial_fill_count > 0 {
            warnings.push(
                "One or more orders were partially filled due to configured liquidity limits."
                    .into(),
            );
        }
        if summary.rejected_buy_count > 0 {
            warnings.push(
                "One or more buy orders were rejected because cash or liquidity was insufficient."
                    .into(),
            );
        }
        if summary.rejected_sell_count > 0 {
            warnings.push(
                "One or more sell orders were rejected because liquidity was insufficient.".into(),
            );
        }
        if self.config.fee_rate == 0.0
            && self.config.fixed_fee == 0.0
            && self.config.buy_slippage == 0.0
            && self.config.sell_slippage == 0.0
        {
            warnings.push(
                "Central fees and slippage are zero; results may be optimistic unless the \
                 strategy defines its own explicit execution costs."
                    .into(),
            );
        }
        if self.config.max_volume_participation.is_none() {
            warnings.push(
                "No market-volume participation cap is configured; fills assume unlimited \
                 liquidity at the modeled price."
                    .into(),
            );
        }
        if self.config.execution_cost_model == ExecutionCostModelName::SquareRoot {
            if summary.impact_fallback_count > 0 {
                warnings.push(
                    "Square-root market impact used the configured fallback because bar volume \
                     was unavailable for one or more fills."
                        .into(),
                );
            }
            warnings.push(
                "Square-root impact is a calibrated bar-based sensitivity model, not a replay \
                 of spread, queue position, or intraday order-book dynamics."
                    .into(),
            );
        }
        warnings
    }

    fn build_results(&self) -> BacktestRunResult {
        let last_market_price = self.last_market_price.unwrap_or(0.0);
        let execution_summary = self.build_execution_summary();
        let warnings = self.build_execution_warnings(&execution_summary);
        let final_equity = self
            .ledger
            .state
            .equity_history
            .last()
            .map(|p| p.equity)
            .unwrap_or(self.config.initial_cash);

        BacktestRunResult {
            equity: self.ledger.state.equity_history.clone(),
            trades: self.ledger.state.trades.clone(),
            final_equity,
            final_cash: self.ledger.state.cash,
            total_trades: self.ledger.state.trades.len(),
            open_layers: self.ledger.state.layers.len(),
            total_interest_earned: self.ledger.state.total_interest_earned,
            total_dividends_received: self.ledger.state.total_dividends_received,
            total_fees_paid: self.ledger.state.total_fees_paid,
            position_quantity: self.ledger.total_quantity(),
            position_value: self.ledger.total_position_value(last_market_price),
            last_market_price,
            execution_cost_model: self.config.execution_cost_model,
            execution_log: self.ledger.state.execution_log.clone(),
            execution_summary,
            warnings,
            corporate_actions_log: self.ledger.state.corporate_actions_log.clone(),
            selic_rates_used: self.ledger.state.selic_rates_used.clone(),
        }
    }
}

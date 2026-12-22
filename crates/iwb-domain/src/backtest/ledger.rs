//! Portfolio ledger and total-return Buy & Hold benchmark builder.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{DomainError, DomainResult};
use crate::execution::{OrderFill, OrderSide};

use super::models::{BacktestState, CorporateActionLogEntry, EquityPoint, Layer, MarketBar, Trade};

#[derive(Debug, Clone)]
pub struct PortfolioLedger {
    pub asset: String,
    pub initial_cash: f64,
    pub state: BacktestState,
}

impl PortfolioLedger {
    pub fn new(asset: impl Into<String>, initial_cash: f64) -> Self {
        Self {
            asset: asset.into(),
            initial_cash,
            state: BacktestState::new(initial_cash),
        }
    }

    pub fn reset(&mut self) {
        self.state = BacktestState::new(self.initial_cash);
    }

    pub fn total_quantity(&self) -> f64 {
        self.state.layers.iter().map(|l| l.quantity).sum()
    }

    pub fn total_position_value(&self, market_price: f64) -> f64 {
        self.total_quantity() * market_price
    }

    pub fn total_cost_basis(&self) -> f64 {
        self.state.layers.iter().map(|l| l.cost).sum()
    }

    pub fn record_snapshot(&mut self, timestamp: DateTime<Utc>, market_price: f64) -> EquityPoint {
        let total_equity = self.state.cash + self.total_quantity() * market_price;
        let point = EquityPoint {
            timestamp,
            equity: total_equity,
            cash: self.state.cash,
        };
        self.state.equity_history.push(point.clone());
        if total_equity > self.state.max_equity {
            self.state.max_equity = total_equity;
        }
        point
    }

    pub fn apply_buy(&mut self, fill: &OrderFill, layer_id: usize) -> Layer {
        let cost = fill.gross_value() + fill.fees;
        self.state.cash -= cost;
        self.state.total_fees_paid += fill.fees;

        let layer = Layer {
            entry_price: fill.fill_price,
            quantity: fill.quantity,
            cost,
            timestamp: fill.filled_at,
            layer_id,
        };
        self.state.layers.push(layer.clone());

        let fill_ratio = fill
            .requested_quantity
            .and_then(|req| if req > 0.0 { Some(fill.quantity / req) } else { None });

        self.state.trades.push(Trade {
            timestamp: fill.filled_at,
            action: "BUY".to_string(),
            price: fill.fill_price,
            quantity: fill.quantity,
            cost,
            fee: fill.fees,
            pnl: None,
            layer: Some(layer_id),
            notional: Some(cost),
            cash_after: Some(self.state.cash),
            position_after: Some(self.total_quantity()),
            reference_after: Some(fill.fill_price),
            requested_quantity: fill.requested_quantity,
            fill_ratio,
        });

        layer
    }

    pub fn apply_sell(&mut self, fill: &OrderFill, layer_id: usize) -> bool {
        let Some(layer_index) = self
            .state
            .layers
            .iter()
            .position(|layer| layer.layer_id == layer_id)
        else {
            return false;
        };

        let layer = self.state.layers[layer_index].clone();
        let sell_quantity = fill.quantity.min(layer.quantity);
        let revenue = (sell_quantity * fill.fill_price) - fill.fees;
        let cost_basis = layer.cost * (sell_quantity / layer.quantity);
        let pnl = revenue - cost_basis;

        self.state.cash += revenue;
        self.state.total_fees_paid += fill.fees;

        let remaining_quantity = layer.quantity - sell_quantity;
        let remaining_cost = layer.cost - cost_basis;

        if remaining_quantity <= 0.000_001 {
            self.state.layers.remove(layer_index);
        } else {
            self.state.layers[layer_index].quantity = remaining_quantity;
            self.state.layers[layer_index].cost = remaining_cost;
        }

        let fill_ratio = fill
            .requested_quantity
            .and_then(|req| if req > 0.0 { Some(sell_quantity / req) } else { None });

        self.state.trades.push(Trade {
            timestamp: fill.filled_at,
            action: "SELL".to_string(),
            price: fill.fill_price,
            quantity: sell_quantity,
            cost: cost_basis,
            fee: fill.fees,
            pnl: Some(pnl),
            layer: Some(layer_id),
            notional: Some(revenue),
            cash_after: Some(self.state.cash),
            position_after: Some(self.total_quantity()),
            reference_after: Some(fill.fill_price),
            requested_quantity: fill.requested_quantity,
            fill_ratio,
        });

        true
    }

    pub fn apply_stock_split(&mut self, split_factor: f64, timestamp: DateTime<Utc>) -> bool {
        if split_factor <= 0.0 {
            return false;
        }
        if self.state.layers.is_empty() {
            self.state.corporate_actions_log.push(CorporateActionLogEntry {
                timestamp,
                action_type: "stock_split".to_string(),
                split_factor: Some(split_factor),
                dividend_per_share: None,
                cash_delta: 0.0,
                affected_layers: Some(0),
                total_shares: None,
                notes: "Split with no open position".to_string(),
            });
            return false;
        }

        for layer in &mut self.state.layers {
            layer.quantity *= split_factor;
            layer.entry_price /= split_factor;
        }

        self.state.corporate_actions_log.push(CorporateActionLogEntry {
            timestamp,
            action_type: "stock_split".to_string(),
            split_factor: Some(split_factor),
            dividend_per_share: None,
            cash_delta: 0.0,
            affected_layers: Some(self.state.layers.len()),
            total_shares: None,
            notes: "Adjusted open layers and entry prices".to_string(),
        });
        true
    }

    pub fn apply_dividend(&mut self, dividend_per_share: f64, timestamp: DateTime<Utc>) {
        if dividend_per_share <= 0.0 {
            return;
        }
        let total_quantity = self.total_quantity();
        if total_quantity <= 0.0 {
            self.state.corporate_actions_log.push(CorporateActionLogEntry {
                timestamp,
                action_type: "dividend".to_string(),
                split_factor: None,
                dividend_per_share: Some(dividend_per_share),
                cash_delta: 0.0,
                affected_layers: None,
                total_shares: Some(0.0),
                notes: "Dividend with no open shares".to_string(),
            });
            return;
        }

        let cash_credit = dividend_per_share * total_quantity;
        self.state.cash += cash_credit;
        self.state.total_dividends_received += cash_credit;

        self.state.corporate_actions_log.push(CorporateActionLogEntry {
            timestamp,
            action_type: "dividend".to_string(),
            split_factor: None,
            dividend_per_share: Some(dividend_per_share),
            cash_delta: cash_credit,
            affected_layers: None,
            total_shares: Some(total_quantity),
            notes: "Dividend credited to cash".to_string(),
        });
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BuyAndHoldBenchmarkPoint {
    pub timestamp: DateTime<Utc>,
    pub equity: f64,
    pub cash: f64,
}

/// Total-return Buy & Hold ledger benchmark with corporate actions (splits + cash dividends).
pub fn build_buy_and_hold_benchmark(
    bars: &[MarketBar],
    initial_capital: f64,
) -> DomainResult<Vec<BuyAndHoldBenchmarkPoint>> {
    if bars.is_empty() {
        return Ok(Vec::new());
    }
    if initial_capital < 0.0 || !initial_capital.is_finite() {
        return Err(DomainError::InvalidInput(
            "initial_capital must be a finite non-negative number".into(),
        ));
    }

    let first = &bars[0];
    if first.close <= 0.0 || !first.close.is_finite() {
        return Err(DomainError::InvalidInput(
            "The first close must be positive for a buy-and-hold benchmark".into(),
        ));
    }

    let mut ledger = PortfolioLedger::new("buy-and-hold", initial_capital);
    let quantity = initial_capital / first.close;
    let fill = OrderFill {
        order_id: format!("benchmark-buy-{}", first.timestamp.to_rfc3339()),
        asset: "buy-and-hold".to_string(),
        side: OrderSide::Buy,
        quantity,
        fill_price: first.close,
        filled_at: first.timestamp,
        fees: 0.0,
        slippage: 0.0,
        requested_quantity: Some(quantity),
        base_slippage: 0.0,
        half_spread: 0.0,
        market_impact: 0.0,
        participation_rate: None,
        volatility_used: None,
        impact_fallback_used: false,
    };
    ledger.apply_buy(&fill, 1);

    let mut points = Vec::with_capacity(bars.len());
    let first_snap = ledger.record_snapshot(first.timestamp, first.close);
    points.push(BuyAndHoldBenchmarkPoint {
        timestamp: first_snap.timestamp,
        equity: first_snap.equity,
        cash: first_snap.cash,
    });

    for bar in &bars[1..] {
        if bar.stock_splits > 0.0 {
            ledger.apply_stock_split(bar.stock_splits, bar.timestamp);
        }
        if bar.dividends > 0.0 {
            ledger.apply_dividend(bar.dividends, bar.timestamp);
        }
        let snap = ledger.record_snapshot(bar.timestamp, bar.close);
        points.push(BuyAndHoldBenchmarkPoint {
            timestamp: snap.timestamp,
            equity: snap.equity,
            cash: snap.cash,
        });
    }

    Ok(points)
}

//! Pluggable, auditable execution-cost models (`fixed` and `square_root`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{DomainError, DomainResult};

use super::OrderSide;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionCostModelName {
    #[default]
    Fixed,
    SquareRoot,
}

impl ExecutionCostModelName {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::SquareRoot => "square_root",
        }
    }

    pub fn parse(value: &str) -> DomainResult<Self> {
        match value {
            "fixed" => Ok(Self::Fixed),
            "square_root" => Ok(Self::SquareRoot),
            _ => Err(DomainError::InvalidInput(format!(
                "execution_cost_model must be one of: fixed, square_root (got '{value}')"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionCostContext {
    pub side: OrderSide,
    pub reference_price: f64,
    pub quantity: f64,
    pub market_volume: Option<f64>,
    pub trailing_volatility: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionCostBreakdown {
    pub fill_price: f64,
    pub base_slippage: f64,
    pub half_spread: f64,
    pub market_impact: f64,
    pub participation_rate: Option<f64>,
    pub volatility_used: Option<f64>,
    pub used_fallback: bool,
}

impl ExecutionCostBreakdown {
    pub fn total_slippage(&self) -> f64 {
        self.base_slippage + self.half_spread + self.market_impact
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionCostParameters {
    pub model: ExecutionCostModelName,
    pub buy_slippage: f64,
    pub sell_slippage: f64,
    pub spread_bps: f64,
    pub impact_coefficient: f64,
    pub impact_fallback_bps: f64,
    pub max_impact_bps: f64,
    pub default_daily_volatility: f64,
}

impl Default for ExecutionCostParameters {
    fn default() -> Self {
        Self {
            model: ExecutionCostModelName::Fixed,
            buy_slippage: 0.0,
            sell_slippage: 0.0,
            spread_bps: 0.0,
            impact_coefficient: 0.5,
            impact_fallback_bps: 10.0,
            max_impact_bps: 500.0,
            default_daily_volatility: 0.02,
        }
    }
}

impl ExecutionCostParameters {
    pub fn validate(&self) -> DomainResult<()> {
        let non_negative = [
            ("buy_slippage", self.buy_slippage),
            ("sell_slippage", self.sell_slippage),
            ("spread_bps", self.spread_bps),
            ("impact_coefficient", self.impact_coefficient),
            ("impact_fallback_bps", self.impact_fallback_bps),
            ("max_impact_bps", self.max_impact_bps),
            ("default_daily_volatility", self.default_daily_volatility),
        ];
        for (name, value) in non_negative {
            if !value.is_finite() || value < 0.0 {
                return Err(DomainError::InvalidInput(format!(
                    "{name} must be a finite non-negative number"
                )));
            }
        }
        if self.buy_slippage > 1.0 || self.sell_slippage > 1.0 {
            return Err(DomainError::InvalidInput(
                "per-side slippage must not exceed 100%".into(),
            ));
        }
        for (name, value) in [
            ("spread_bps", self.spread_bps),
            ("impact_fallback_bps", self.impact_fallback_bps),
            ("max_impact_bps", self.max_impact_bps),
        ] {
            if value > 10_000.0 {
                return Err(DomainError::InvalidInput(format!(
                    "{name} must not exceed 10,000 basis points"
                )));
            }
        }
        if self.impact_coefficient > 100.0 {
            return Err(DomainError::InvalidInput(
                "impact_coefficient must not exceed 100".into(),
            ));
        }
        if self.default_daily_volatility > 10.0 {
            return Err(DomainError::InvalidInput(
                "default_daily_volatility must not exceed 10".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionCostModel {
    pub parameters: ExecutionCostParameters,
}

impl ExecutionCostModel {
    pub fn new(parameters: ExecutionCostParameters) -> DomainResult<Self> {
        parameters.validate()?;
        Ok(Self { parameters })
    }

    pub fn quote(&self, context: ExecutionCostContext) -> DomainResult<ExecutionCostBreakdown> {
        if context.reference_price <= 0.0 || !context.reference_price.is_finite() {
            return Err(DomainError::InvalidInput(
                "reference_price must be a finite positive number".into(),
            ));
        }

        let base_rate = match context.side {
            OrderSide::Buy => self.parameters.buy_slippage,
            OrderSide::Sell => self.parameters.sell_slippage,
        };
        let base_slippage = context.reference_price * base_rate;
        let half_spread = context.reference_price * self.parameters.spread_bps / 20_000.0;
        let mut market_impact = 0.0;
        let mut participation = None;
        let mut volatility_used = None;
        let mut used_fallback = false;

        if self.parameters.model == ExecutionCostModelName::SquareRoot {
            let valid_volume = context
                .market_volume
                .filter(|&v| v > 0.0 && context.quantity > 0.0);
            if let Some(volume) = valid_volume {
                let part = (context.quantity / volume).max(0.0);
                participation = Some(part);
                let vol = match context.trailing_volatility {
                    Some(v) if v > 0.0 && v.is_finite() => v,
                    _ => self.parameters.default_daily_volatility,
                };
                volatility_used = Some(vol);
                let mut impact_rate = self.parameters.impact_coefficient * vol * part.sqrt();
                impact_rate = impact_rate.min(self.parameters.max_impact_bps / 10_000.0);
                market_impact = context.reference_price * impact_rate;
            } else {
                used_fallback = true;
                market_impact =
                    context.reference_price * self.parameters.impact_fallback_bps / 10_000.0;
            }
        }

        let adverse_cost = base_slippage + half_spread + market_impact;
        let direction = match context.side {
            OrderSide::Buy => 1.0,
            OrderSide::Sell => -1.0,
        };
        let fill_price = context.reference_price + direction * adverse_cost;
        if fill_price <= 0.0 || !fill_price.is_finite() {
            return Err(DomainError::InvariantViolation(
                "execution costs produced a non-positive fill price".into(),
            ));
        }

        Ok(ExecutionCostBreakdown {
            fill_price,
            base_slippage,
            half_spread,
            market_impact,
            participation_rate: participation,
            volatility_used,
            used_fallback,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OrderFill {
    pub order_id: String,
    pub asset: String,
    pub side: OrderSide,
    pub quantity: f64,
    pub fill_price: f64,
    pub filled_at: DateTime<Utc>,
    pub fees: f64,
    pub slippage: f64,
    pub requested_quantity: Option<f64>,
    pub base_slippage: f64,
    pub half_spread: f64,
    pub market_impact: f64,
    pub participation_rate: Option<f64>,
    pub volatility_used: Option<f64>,
    pub impact_fallback_used: bool,
}

impl OrderFill {
    pub fn gross_value(&self) -> f64 {
        self.quantity * self.fill_price
    }

    pub fn net_cash_flow(&self) -> f64 {
        let direction = match self.side {
            OrderSide::Buy => -1.0,
            OrderSide::Sell => 1.0,
        };
        (self.gross_value() * direction) - self.fees
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionLogEvent {
    pub timestamp: DateTime<Utc>,
    pub event_type: String,
    pub side: OrderSide,
    pub requested_quantity: f64,
    pub filled_quantity: f64,
    pub fill_ratio: f64,
    pub requested_price: f64,
    pub fill_price: Option<f64>,
    pub fees: f64,
    pub slippage: f64,
    pub base_slippage: f64,
    pub half_spread: f64,
    pub market_impact: f64,
    pub participation_rate: Option<f64>,
    pub volatility_used: Option<f64>,
    pub impact_fallback_used: bool,
    pub execution_cost_model: ExecutionCostModelName,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionSummary {
    pub fill_count: usize,
    pub partial_fill_count: usize,
    pub rejected_buy_count: usize,
    pub rejected_sell_count: usize,
    pub rejected_order_count: usize,
    pub liquidity_constrained: bool,
    pub requested_quantity_total: f64,
    pub filled_quantity_total: f64,
    pub execution_cost_model: ExecutionCostModelName,
    pub base_slippage_cost_total: f64,
    pub spread_cost_total: f64,
    pub market_impact_cost_total: f64,
    pub impact_fallback_count: usize,
}

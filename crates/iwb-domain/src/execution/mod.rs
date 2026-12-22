pub mod calibration;
pub mod costs;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use calibration::{
    CALIBRATION_SCHEMA_VERSION, CalibrationParameters, CalibrationSource, CalibrationSplit,
    CalibrationValidation, ExecutionCalibrationProfile, ObservedFill, calibrate_observed_fills,
};
pub use costs::{
    ExecutionCostBreakdown, ExecutionCostContext, ExecutionCostModel, ExecutionCostModelName,
    ExecutionCostParameters, ExecutionLogEvent, ExecutionSummary, OrderFill,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderSide {
    Buy,
    Sell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrderType {
    Market,
    Limit,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlippageModel {
    Zero,
    FixedBps { bps: f64 },
    VolumeShare { impact_factor: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommissionModel {
    Zero,
    FlatPerOrder { amount: f64 },
    PercentNotional { bps: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionFill {
    pub timestamp: DateTime<Utc>,
    pub asset_id: String,
    pub side: OrderSide,
    pub quantity: f64,
    pub fill_price: f64,
    pub commission: f64,
    pub slippage: f64,
}

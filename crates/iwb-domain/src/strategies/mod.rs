pub mod catalog;
pub mod core_strategies;
pub mod grid;
pub mod martingale;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use catalog::{
    SETUP_SCORE_METHODOLOGY, ScoreDimension, SetupRunInput, StrategyCatalogPayload,
    StrategyDiversificationMetrics, StrategySetupDraft, StrategySetupPlan, StrategySetupScore,
    build_strategy_by_key, build_strategy_catalog, build_strategy_setup_plan,
    build_strategy_setup_scores, calculate_strategy_diversification_metrics,
    score_setup_data_validity,
};
pub use core_strategies::{
    BreakoutStrategy, BuyAndHoldStrategy, DCAHybridStrategy, MeanReversionStrategy,
    SimpleDCAStrategy, TrendMACrossStrategy,
};
pub use grid::{AdaptiveCoreGridStrategy, GridTradeRecord, LongOnlyPriceLadderStrategy, RegraAGridStrategy};
pub use martingale::{
    MartingaleATRStrategy, MartingaleFixedStrategy, MartingaleRiskCapStrategy,
    MartingaleTrailingTPStrategy, MartingaleVolatilityStrategy,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum StrategyCategory {
    TrendFollowing,
    MeanReversion,
    BuyAndHold,
    Volatility,
    Pairs,
    PositionSizing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategyParameterSpec {
    pub name: String,
    pub kind: String,
    pub default_value: serde_json::Value,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategyDescriptor {
    pub strategy_id: String,
    pub display_name: String,
    pub category: StrategyCategory,
    pub parameters: Vec<StrategyParameterSpec>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategyRadarEntry {
    pub radar_id: String,
    pub strategy_id: String,
    pub asset_id: String,
    pub signal_state: String,
    pub score: f64,
    pub evaluated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct StrategySetupRun {
    pub setup_run_id: String,
    pub strategy_id: String,
    pub asset_id: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

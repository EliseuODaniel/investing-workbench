pub mod runner;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::optimizations::OptimizationObjective;

pub use runner::{
    WalkForwardCandidateSpec, WalkForwardExecutionReport, WalkForwardMetricsSnapshot,
    WalkForwardRunConfig, WalkForwardStrategySummary, WalkForwardWindowResult,
    run_rolling_walkforward,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardWindow {
    pub fold_index: usize,
    pub in_sample_start: NaiveDate,
    pub in_sample_end: NaiveDate,
    pub out_of_sample_start: NaiveDate,
    pub out_of_sample_end: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardRequest {
    pub config_path: String,
    pub strategy_name: String,
    pub objective: OptimizationObjective,
    pub folds: usize,
    pub in_sample_ratio: f64,
    pub anchored: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardFoldResult {
    pub window: WalkForwardWindow,
    pub in_sample_score: f64,
    pub out_of_sample_score: f64,
    pub efficiency_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct WalkForwardSummary {
    pub walkforward_id: String,
    pub folds: Vec<WalkForwardFoldResult>,
    pub mean_oos_score: f64,
    pub degradation_pct: Option<f64>,
}

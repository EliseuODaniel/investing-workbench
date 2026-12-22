pub mod runner;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use utoipa::ToSchema;

pub use runner::{
    DeflatedSharpeSummary, OptimizationDirection, OptimizationExecutionReport, OptimizationMode,
    OptimizationResearchValidation, OptimizationRunConfig, OptimizationTrialLedgerEntry,
    TrialLedgerSummary, expand_search_space, run_parallel_optimization,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OptimizationObjective {
    SharpeRatio,
    TotalReturn,
    MaxDrawdown,
    MarRatio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SearchSpaceAxis {
    Values {
        name: String,
        values: Vec<serde_json::Value>,
    },
    Range {
        name: String,
        start: f64,
        stop: f64,
        step: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationPlanRequest {
    pub config_path: String,
    pub strategy_name: String,
    pub objective: OptimizationObjective,
    pub axes: Vec<SearchSpaceAxis>,
    pub max_trials: Option<usize>,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationTrial {
    pub trial_index: usize,
    pub parameters: BTreeMap<String, serde_json::Value>,
    pub score: Option<f64>,
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct OptimizationResult {
    pub optimization_id: String,
    pub objective: OptimizationObjective,
    pub total_trials: usize,
    pub best_trial: Option<OptimizationTrial>,
    pub trials: Vec<OptimizationTrial>,
}

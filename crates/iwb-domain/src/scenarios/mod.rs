pub mod wege3_regra_a;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use wege3_regra_a::{
    Wege3BenchmarkOutcome, Wege3EquityMetrics, Wege3ScenarioReport, Wege3VariantOutcome,
    Wege3VariantSpec, run_wege3_regra_a_scenario, standard_wege3_variants,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ScenarioShock {
    pub asset_or_factor: String,
    pub return_shock_pct: f64,
    pub rate_shock_bps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ScenarioSpec {
    pub scenario_id: String,
    pub name: String,
    pub description: String,
    pub shocks: Vec<ScenarioShock>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ScenarioImpactResult {
    pub scenario_id: String,
    pub portfolio_return_pct: f64,
    pub worst_component_asset_id: Option<String>,
    pub worst_component_impact_pct: Option<f64>,
}

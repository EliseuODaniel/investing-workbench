pub mod research_readiness;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use research_readiness::{
    DataAssuranceInput, ExecutionCalibrationReceipt, ForwardPaperReconciliationReceipt,
    RESEARCH_READINESS_SCHEMA_VERSION, ResearchReadinessCheck, ResearchReadinessInput,
    ResearchReadinessLevel, ResearchReadinessReport, SealedHoldoutReceipt,
    build_research_readiness,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReadinessStatus {
    Ready,
    Degraded,
    NotReady,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ReadinessCheck {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ReadinessReport {
    pub status: ReadinessStatus,
    pub checks: Vec<ReadinessCheck>,
    pub checked_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SystemStatusSnapshot {
    pub service: String,
    pub version: String,
    pub runtime: String,
    pub status: ReadinessStatus,
    pub started_at: DateTime<Utc>,
    pub runs_count: u64,
    pub jobs_count: u64,
    pub datasets_count: u64,
    pub checks: Vec<ReadinessCheck>,
}

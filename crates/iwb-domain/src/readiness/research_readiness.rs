//! Explicit promotion gates (`iwb.research-readiness.v1`) for interpreting backtest evidence.
//!
//! Classifies `exploratory`, `controlled_backtest`, `calibrated_backtest` and supports
//! explicit `SealedHoldoutReceipt` and `ForwardPaperReconciliationReceipt`.
//! `promotion_allowed` remains `false` unless ALL controlled/calibrated gates AND BOTH
//! verified receipts are supplied.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub const RESEARCH_READINESS_SCHEMA_VERSION: &str = "iwb.research-readiness.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResearchReadinessLevel {
    Exploratory,
    ControlledBacktest,
    CalibratedBacktest,
    ExecutionGrade,
}

impl ResearchReadinessLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Exploratory => "exploratory",
            Self::ControlledBacktest => "controlled_backtest",
            Self::CalibratedBacktest => "calibrated_backtest",
            Self::ExecutionGrade => "execution_grade",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
pub struct DataAssuranceInput {
    pub requirement_met: bool,
    pub observed_level: String,
    #[serde(default)]
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ExecutionCalibrationReceipt {
    pub beats_fixed_baseline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct SealedHoldoutReceipt {
    pub receipt_id: String,
    pub holdout_start: NaiveDate,
    pub holdout_end: NaiveDate,
    pub sha256_digest: String,
    pub verified: bool,
    pub sealed_at: DateTime<Utc>,
    pub summary: Option<String>,
}

impl SealedHoldoutReceipt {
    pub fn is_valid(&self) -> bool {
        self.verified
            && !self.receipt_id.trim().is_empty()
            && !self.sha256_digest.trim().is_empty()
            && self.holdout_end >= self.holdout_start
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ForwardPaperReconciliationReceipt {
    pub receipt_id: String,
    pub venue_or_broker: String,
    pub period_start: NaiveDate,
    pub period_end: NaiveDate,
    pub reconciled_fill_count: usize,
    pub max_slippage_drift_bps: f64,
    pub verified: bool,
    pub reconciled_at: DateTime<Utc>,
    pub summary: Option<String>,
}

impl ForwardPaperReconciliationReceipt {
    pub fn is_valid(&self) -> bool {
        self.verified
            && !self.receipt_id.trim().is_empty()
            && !self.venue_or_broker.trim().is_empty()
            && self.period_end >= self.period_start
            && self.reconciled_fill_count > 0
            && self.max_slippage_drift_bps.is_finite()
            && self.max_slippage_drift_bps >= 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ResearchReadinessInput {
    pub data_assurance: DataAssuranceInput,
    pub execution_cost_model: String,
    pub max_volume_participation: Option<f64>,
    pub execution_calibration: Option<ExecutionCalibrationReceipt>,
    #[serde(default)]
    pub sealed_holdout_receipt: Option<SealedHoldoutReceipt>,
    #[serde(default)]
    pub forward_reconciliation_receipt: Option<ForwardPaperReconciliationReceipt>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ResearchReadinessCheck {
    pub check_id: String,
    pub passed: bool,
    pub evidence: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ResearchReadinessReport {
    pub schema_version: String,
    pub level: ResearchReadinessLevel,
    pub promotion_allowed: bool,
    pub execution_grade: bool,
    pub checks: Vec<ResearchReadinessCheck>,
    pub blocking_checks: Vec<String>,
    pub next_required_actions: Vec<String>,
}

pub fn build_research_readiness(input: &ResearchReadinessInput) -> ResearchReadinessReport {
    let point_in_time = input.data_assurance.requirement_met
        && matches!(
            input.data_assurance.observed_level.as_str(),
            "point_in_time" | "authoritative_point_in_time"
        );
    let bounded_liquidity = input.max_volume_participation.is_some();
    let variable_costs = input.execution_cost_model == "square_root";
    let calibrated_costs = input
        .execution_calibration
        .as_ref()
        .is_some_and(|cal| cal.beats_fixed_baseline);

    let complete_return_data = !input.data_assurance.limitations.iter().any(|item| {
        let lower = item.to_lowercase();
        lower.contains("corporate action") || lower.contains("complete economic return")
    });

    let holdout_verified = input
        .sealed_holdout_receipt
        .as_ref()
        .is_some_and(SealedHoldoutReceipt::is_valid);
    let forward_verified = input
        .forward_reconciliation_receipt
        .as_ref()
        .is_some_and(ForwardPaperReconciliationReceipt::is_valid);

    let controlled = point_in_time && complete_return_data && bounded_liquidity && variable_costs;
    let calibrated = controlled && calibrated_costs;
    let promotion_allowed = calibrated && holdout_verified && forward_verified;

    let level = if promotion_allowed {
        ResearchReadinessLevel::ExecutionGrade
    } else if calibrated {
        ResearchReadinessLevel::CalibratedBacktest
    } else if controlled {
        ResearchReadinessLevel::ControlledBacktest
    } else {
        ResearchReadinessLevel::Exploratory
    };

    let holdout_evidence = match &input.sealed_holdout_receipt {
        Some(r) if r.is_valid() => format!(
            "Verified sealed holdout receipt '{}' ({} to {}).",
            r.receipt_id, r.holdout_start, r.holdout_end
        ),
        Some(r) => format!(
            "Sealed holdout receipt '{}' is present but not verified.",
            r.receipt_id
        ),
        None => "This standalone run has no independently sealed strategy holdout receipt."
            .to_string(),
    };

    let forward_evidence = match &input.forward_reconciliation_receipt {
        Some(r) if r.is_valid() => format!(
            "Verified forward/paper reconciliation receipt '{}' on {} ({} fills).",
            r.receipt_id, r.venue_or_broker, r.reconciled_fill_count
        ),
        Some(r) => format!(
            "Forward/paper reconciliation receipt '{}' is present but not verified.",
            r.receipt_id
        ),
        None => "No broker or paper-trading reconciliation receipt is attached.".to_string(),
    };

    let checks = vec![
        check(
            "causal_execution",
            true,
            "Signals and orders follow the versioned causal execution policy.",
        ),
        check(
            "point_in_time_data",
            point_in_time,
            "Dataset temporal evidence satisfies a point-in-time requirement.",
        ),
        check(
            "complete_return_data",
            complete_return_data,
            "Data limitations do not report missing point-in-time corporate actions.",
        ),
        check(
            "bounded_liquidity",
            bounded_liquidity,
            "Order size is capped as a share of observed bar volume.",
        ),
        check(
            "variable_execution_costs",
            variable_costs,
            "Execution costs react to spread, volatility, and volume participation.",
        ),
        check(
            "observed_fill_calibration",
            calibrated_costs,
            "Cost calibration beat a fixed-cost baseline on a chronological holdout.",
        ),
        check("untouched_strategy_holdout", holdout_verified, &holdout_evidence),
        check(
            "live_or_paper_reconciliation",
            forward_verified,
            &forward_evidence,
        ),
    ];

    let blocking_checks: Vec<String> = checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| c.check_id.clone())
        .collect();

    let mut next_required_actions = Vec::new();
    if !holdout_verified {
        next_required_actions
            .push("Validate the selected strategy on an untouched, sealed holdout period.".into());
    }
    if !forward_verified {
        next_required_actions.push(
            "Reconcile signals and fills against forward paper or live broker records.".into(),
        );
    }

    ResearchReadinessReport {
        schema_version: RESEARCH_READINESS_SCHEMA_VERSION.to_string(),
        level,
        promotion_allowed,
        execution_grade: promotion_allowed,
        checks,
        blocking_checks,
        next_required_actions,
    }
}

fn check(check_id: &str, passed: bool, evidence: &str) -> ResearchReadinessCheck {
    ResearchReadinessCheck {
        check_id: check_id.to_string(),
        passed,
        evidence: evidence.to_string(),
    }
}

//! B3 Pairs Trading domain module.
//!
//! Preserves the existing public job/radar DTOs while providing the full
//! cointegration statistics, screening, walk-forward backtesting, IBOV
//! reconstitution planning, and batch sensitivity engine.

pub mod backtester;
pub mod models;
pub mod reconstitution;
pub mod screener;
pub mod statistics;

#[cfg(test)]
mod tests;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use backtester::CointegrationPairsBacktester;
pub use models::{
    AdjustedOhlcvBar, BorrowOverride, ClosedPairTrade, EquityPoint, OhlcvBar, OpenPairPosition,
    OrderAction, PairSelection, PairsBacktestResult, PairsTradingConfig, PendingOrder,
    PortfolioConstruction, RegimeFilter, SpreadDirection, UniverseAsset,
};
pub use reconstitution::{
    build_bdi_pdf_url, build_reconstitution_segment_plan, default_sensitivity_scenarios,
    iter_rebalance_anchor_dates, run_batch_sensitivity, IbovSnapshot, ReconstitutionSegmentPlan,
    SensitivityScenario, SensitivityScenarioResult, IBOV_REBALANCE_MONTHS,
};
pub use screener::{
    candidate_ranking_components, candidate_rejection_reasons, screen_universe_pairs,
    PairCandidateDiagnostics, RankingComponents, RejectedPairDiagnostics, UniverseScreenerResult,
};
pub use statistics::{
    adfuller, analyze_cointegration, apply_split_adjustment, compute_zscore, engle_granger_coint,
    estimate_half_life, estimate_pair_stability, estimate_short_borrow_profile,
    evaluate_pair_orientations, fit_ols, mackinnon_critical_values, mackinnon_pvalue, median,
    pct_change, pearson_corr, pop_std, sample_std, AdfCriticalValues, AdfRegression, AdfResult,
    CointegrationResult, PairOrientation, PairStabilityResult, RegressionResult, ShortBorrowParams,
    ShortBorrowProfile,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PairsJobStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CointegrationStats {
    pub adf_statistic: f64,
    pub p_value: f64,
    pub hedge_ratio: f64,
    pub half_life_days: Option<f64>,
    pub current_zscore: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairsBacktestRequest {
    pub leg_a: String,
    pub leg_b: String,
    pub lookback_days: usize,
    pub entry_zscore: f64,
    pub exit_zscore: f64,
    pub stop_zscore: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairsRadarEntry {
    pub pair_id: String,
    pub leg_a: String,
    pub leg_b: String,
    pub stats: CointegrationStats,
    pub evaluated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct PairsJobState {
    pub job_id: String,
    pub leg_a: String,
    pub leg_b: String,
    pub status: PairsJobStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

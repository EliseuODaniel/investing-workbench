pub mod engine;
pub mod ledger;
pub mod models;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::common::WarningItem;

pub use engine::{
    BacktestEngine, Strategy, adjust_price_series_for_split, limit_fill_price,
    resolve_strategy_execution_price, stop_fill_price,
};
pub use ledger::{BuyAndHoldBenchmarkPoint, PortfolioLedger, build_buy_and_hold_benchmark};
pub use models::{
    BacktestEngineConfig, BacktestRunResult, BacktestState, CashYieldFrequency, CashYieldTiming,
    CorporateActionEvent, CorporateActionKind, CorporateActionLogEntry, EquityPoint, Layer,
    MarketBar, Trade,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct BacktestConfigRef {
    pub config_path: String,
    pub strategies: Vec<String>,
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BacktestMetrics {
    pub total_return_pct: f64,
    pub cagr_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe_ratio: Option<f64>,
    pub mar_ratio: Option<f64>,
    pub win_rate_pct: Option<f64>,
    pub trade_count: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BacktestRunSummary {
    pub run_id: String,
    pub config_path: String,
    pub strategy_name: String,
    pub created_at: DateTime<Utc>,
    pub metrics: BacktestMetrics,
    pub warnings: Vec<WarningItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BacktestJobStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BacktestJobState {
    pub job_id: String,
    pub idempotency_key: String,
    pub status: BacktestJobStatus,
    pub progress_pct: f32,
    pub run_id: Option<String>,
    pub error_message: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

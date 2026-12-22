pub mod metrics;
pub mod montecarlo;
pub mod research_validation;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

pub use metrics::{DEFAULT_RISK_FREE_RATE, PerformanceMetrics, calculate_metrics};
pub use montecarlo::{
    MonteCarloMethod, MonteCarloPathStats, MonteCarloSimulationPoint, MonteCarloStrategySummary,
    compute_path_stats, extract_normalized_trade_returns, resolve_block_size,
    run_moving_block_monte_carlo, sample_trade_returns,
};
pub use research_validation::{
    CscvPboResult, EULER_MASCHERONI, deflated_sharpe_probability, expected_maximum_sharpe,
    probability_of_backtest_overfitting,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ReturnSeriesStats {
    pub observations: usize,
    pub total_return_pct: f64,
    pub cagr_pct: f64,
    pub annualized_volatility_pct: f64,
    pub sharpe_ratio: Option<f64>,
    pub sortino_ratio: Option<f64>,
    pub calmar_ratio: Option<f64>,
    pub skewness: Option<f64>,
    pub excess_kurtosis: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct DrawdownStats {
    pub max_drawdown_pct: f64,
    pub peak_date: Option<NaiveDate>,
    pub trough_date: Option<NaiveDate>,
    pub recovery_date: Option<NaiveDate>,
    pub max_duration_days: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct RollingMetricPoint {
    pub date: NaiveDate,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CorrelationMatrix {
    pub labels: Vec<String>,
    pub matrix: Vec<Vec<f64>>,
}

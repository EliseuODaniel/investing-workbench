//! Core backtest domain models (`causal-execution-v2`).

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::execution::{ExecutionCostModelName, ExecutionLogEvent, ExecutionSummary};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct MarketBar {
    pub timestamp: DateTime<Utc>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    #[serde(default)]
    pub dividends: f64,
    #[serde(default)]
    pub stock_splits: f64,
}

impl MarketBar {
    pub fn from_date(
        date: NaiveDate,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    ) -> Self {
        let timestamp = date
            .and_hms_opt(0, 0, 0)
            .expect("midnight is valid")
            .and_utc();
        Self {
            timestamp,
            open,
            high,
            low,
            close,
            volume,
            dividends: 0.0,
            stock_splits: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CorporateActionKind {
    StockSplit,
    Dividend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CorporateActionEvent {
    pub kind: CorporateActionKind,
    pub timestamp: DateTime<Utc>,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Layer {
    pub entry_price: f64,
    pub quantity: f64,
    pub cost: f64,
    pub timestamp: DateTime<Utc>,
    pub layer_id: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct Trade {
    pub timestamp: DateTime<Utc>,
    pub action: String,
    pub price: f64,
    pub quantity: f64,
    pub cost: f64,
    pub fee: f64,
    pub pnl: Option<f64>,
    pub layer: Option<usize>,
    pub notional: Option<f64>,
    pub cash_after: Option<f64>,
    pub position_after: Option<f64>,
    pub reference_after: Option<f64>,
    pub requested_quantity: Option<f64>,
    pub fill_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CorporateActionLogEntry {
    pub timestamp: DateTime<Utc>,
    pub action_type: String,
    pub split_factor: Option<f64>,
    pub dividend_per_share: Option<f64>,
    pub cash_delta: f64,
    pub affected_layers: Option<usize>,
    pub total_shares: Option<f64>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct EquityPoint {
    pub timestamp: DateTime<Utc>,
    pub equity: f64,
    pub cash: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BacktestState {
    pub cash: f64,
    pub layers: Vec<Layer>,
    pub equity_history: Vec<EquityPoint>,
    pub trades: Vec<Trade>,
    pub max_equity: f64,
    pub total_interest_earned: f64,
    pub selic_rates_used: BTreeMap<String, f64>,
    pub total_dividends_received: f64,
    pub total_fees_paid: f64,
    pub corporate_actions_log: Vec<CorporateActionLogEntry>,
    pub execution_log: Vec<ExecutionLogEvent>,
}

impl BacktestState {
    pub fn new(initial_cash: f64) -> Self {
        Self {
            cash: initial_cash,
            layers: Vec::new(),
            equity_history: Vec::new(),
            trades: Vec::new(),
            max_equity: initial_cash,
            total_interest_earned: 0.0,
            selic_rates_used: BTreeMap::new(),
            total_dividends_received: 0.0,
            total_fees_paid: 0.0,
            corporate_actions_log: Vec::new(),
            execution_log: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CashYieldFrequency {
    #[default]
    Monthly,
    Daily,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, Default)]
#[serde(rename_all = "snake_case")]
pub enum CashYieldTiming {
    #[default]
    StartOfBar,
    EndOfBar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BacktestEngineConfig {
    pub initial_cash: f64,
    pub apply_cash_yield: bool,
    pub selic_rate_annual: f64,
    pub yield_frequency: CashYieldFrequency,
    pub cash_yield_timing: CashYieldTiming,
    /// Optional daily SELIC lookup by `YYYY-MM-DD` (daily rate) or `YYYY-MM` (monthly rate).
    #[serde(default)]
    pub custom_selic_rates: BTreeMap<String, f64>,
    pub asset: String,
    pub timeframe: String,
    pub close_positions_at_end: bool,
    pub fee_rate: f64,
    pub fixed_fee: f64,
    pub buy_slippage: f64,
    pub sell_slippage: f64,
    pub execution_cost_model: ExecutionCostModelName,
    pub spread_bps: f64,
    pub impact_coefficient: f64,
    pub impact_fallback_bps: f64,
    pub max_impact_bps: f64,
    pub default_daily_volatility: f64,
    pub execution_volatility_window: usize,
    pub max_volume_participation: Option<f64>,
    pub allow_partial_fills: bool,
    pub min_fill_quantity: f64,
}

impl Default for BacktestEngineConfig {
    fn default() -> Self {
        Self {
            initial_cash: 30_000.0,
            apply_cash_yield: false,
            selic_rate_annual: 0.13,
            yield_frequency: CashYieldFrequency::Monthly,
            cash_yield_timing: CashYieldTiming::StartOfBar,
            custom_selic_rates: BTreeMap::new(),
            asset: "BTC-BRL".to_string(),
            timeframe: "1d".to_string(),
            close_positions_at_end: true,
            fee_rate: 0.0,
            fixed_fee: 0.0,
            buy_slippage: 0.0,
            sell_slippage: 0.0,
            execution_cost_model: ExecutionCostModelName::Fixed,
            spread_bps: 0.0,
            impact_coefficient: 0.5,
            impact_fallback_bps: 10.0,
            max_impact_bps: 500.0,
            default_daily_volatility: 0.02,
            execution_volatility_window: 20,
            max_volume_participation: None,
            allow_partial_fills: true,
            min_fill_quantity: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct BacktestRunResult {
    pub equity: Vec<EquityPoint>,
    pub trades: Vec<Trade>,
    pub final_equity: f64,
    pub final_cash: f64,
    pub total_trades: usize,
    pub open_layers: usize,
    pub total_interest_earned: f64,
    pub total_dividends_received: f64,
    pub total_fees_paid: f64,
    pub position_quantity: f64,
    pub position_value: f64,
    pub last_market_price: f64,
    pub execution_cost_model: ExecutionCostModelName,
    pub execution_log: Vec<ExecutionLogEvent>,
    pub execution_summary: ExecutionSummary,
    pub warnings: Vec<String>,
    pub corporate_actions_log: Vec<CorporateActionLogEntry>,
    pub selic_rates_used: BTreeMap<String, f64>,
}

"""Pydantic contracts owned by the run application module."""

from __future__ import annotations

from datetime import datetime
from typing import Any

from pydantic import BaseModel, Field


class BacktestRequest(BaseModel):
    """Input contract for one backtest run."""

    config_path: str | None = Field(None, max_length=1024, description="Path to config file")
    strategies: list[str] | None = Field(None, max_length=50, description="Strategy names to run")
    start_date: str | None = Field(None, pattern=r"^\d{4}-\d{2}-\d{2}$")
    end_date: str | None = Field(None, pattern=r"^\d{4}-\d{2}-\d{2}$")
    initial_capital: float | None = Field(None, gt=0, description="Initial capital")
    base_bet: float | None = Field(None, gt=0, description="Base bet size")
    multiplier: float | None = Field(None, gt=0, description="Bet multiplier")
    drop_step: float | None = Field(None, ge=0, le=1, description="Price drop step")
    take_profit: float | None = Field(None, ge=0, le=10, description="Take profit percentage")
    max_layers: int | None = Field(None, ge=1, le=1000, description="Maximum number of layers")
    data_source: str | None = Field(None, description="Logical data source name")
    data_interval: str | None = Field(
        None,
        pattern=r"^(1m|2m|5m|15m|30m|60m|90m|1h|1d|5d|1wk|1mo|3mo)$",
        description="Source bar interval",
    )
    cache_path: str | None = Field(None, description="Local dataset cache path to use")
    force_download: bool | None = Field(False, description="Force data download")
    apply_cash_yield: bool | None = Field(None, description="Enable cash yield based on SELIC rate")
    selic_rate_annual: float | None = Field(None, ge=0, le=10, description="Annual SELIC rate")
    use_real_selic: bool | None = Field(None, description="Use real SELIC reference rates")
    selic_path: str | None = Field(None, description="Path to SELIC data file")
    selic_fallback_rate: float | None = Field(None, ge=0, le=10, description="Annual fallback rate")
    fee_rate: float | None = Field(None, ge=0, le=1, description="Percentage trade fee")
    fixed_fee: float | None = Field(None, ge=0, description="Fixed fee applied to each trade")
    buy_slippage: float | None = Field(None, ge=0, le=1, description="Positive buy slippage")
    sell_slippage: float | None = Field(None, ge=0, le=1, description="Negative sell slippage")
    execution_cost_model: str | None = Field(
        None, pattern=r"^(fixed|square_root)$", description="Execution-cost model"
    )
    spread_bps: float | None = Field(None, ge=0, le=10_000, description="Quoted full spread")
    impact_coefficient: float | None = Field(None, ge=0, le=100)
    impact_fallback_bps: float | None = Field(None, ge=0, le=10_000)
    max_impact_bps: float | None = Field(None, ge=0, le=10_000)
    default_daily_volatility: float | None = Field(None, ge=0, le=10)
    execution_volatility_window: int | None = Field(None, ge=2, le=2_000)
    execution_calibration_path: str | None = Field(None, max_length=1024)
    max_volume_participation: float | None = Field(
        None, gt=0, le=1, description="Optional share of bar volume available per bar"
    )
    allow_partial_fills: bool | None = Field(None, description="Allow partial fills")
    min_fill_quantity: float | None = Field(None, gt=0, description="Minimum executable quantity")
    benchmarks: list[str] | None = Field(None, max_length=50, description="Benchmarks to include")
    include_selic_benchmark: bool | None = Field(None, description="Include SELIC benchmark")
    include_buy_hold_benchmark: bool | None = Field(True, description="Include buy and hold")
    data_manifest_path: str | None = Field(None, max_length=1024)
    data_assurance_requirement: str | None = Field(
        None,
        pattern=r"^(best_available|point_in_time|authoritative_point_in_time)$",
        description="Minimum independently auditable data-assurance level",
    )


class Trade(BaseModel):
    timestamp: datetime
    action: str
    price: float
    quantity: float
    cost: float | None = None
    pnl: float | None = None
    layer: int | None = None
    requested_quantity: float | None = None
    fill_ratio: float | None = None


class EquityPoint(BaseModel):
    timestamp: datetime
    equity: float
    cash: float


class StrategyMetrics(BaseModel):
    total_return: float
    cagr: float
    sharpe_ratio: float
    sortino_ratio: float
    max_drawdown: float
    hit_rate: float
    profit_factor: float
    total_trades: int
    avg_trade_pnl: float
    volatility: float
    total_interest_earned: float = 0.0
    total_fees_paid: float = 0.0
    total_dividends_received: float = 0.0
    return_observations: int = 0
    return_skewness: float = 0.0
    return_kurtosis: float = 3.0
    probabilistic_sharpe_ratio: float = 0.5
    selic_rates_used: list[dict[str, Any]] | None = None


class ExecutionEvent(BaseModel):
    timestamp: datetime
    event_type: str
    side: str
    requested_quantity: float
    filled_quantity: float
    fill_ratio: float
    requested_price: float
    fill_price: float | None = None
    fees: float = 0.0
    slippage: float = 0.0
    base_slippage: float = 0.0
    half_spread: float = 0.0
    market_impact: float = 0.0
    participation_rate: float | None = None
    volatility_used: float | None = None
    impact_fallback_used: bool = False
    execution_cost_model: str = "fixed"
    message: str


class ExecutionSummary(BaseModel):
    fill_count: int = 0
    partial_fill_count: int = 0
    rejected_buy_count: int = 0
    rejected_sell_count: int = 0
    rejected_order_count: int = 0
    liquidity_constrained: bool = False
    requested_quantity_total: float = 0.0
    filled_quantity_total: float = 0.0
    execution_cost_model: str = "fixed"
    base_slippage_cost_total: float = 0.0
    spread_cost_total: float = 0.0
    market_impact_cost_total: float = 0.0
    impact_fallback_count: int = 0


class StrategyResult(BaseModel):
    strategy_name: str
    equity: list[EquityPoint]
    trades: list[Trade]
    metrics: StrategyMetrics
    start_price: float
    end_price: float
    execution_log: list[ExecutionEvent] = Field(default_factory=list)
    execution_summary: ExecutionSummary = Field(default_factory=ExecutionSummary)
    warnings: list[str] = Field(default_factory=list)


class BenchmarkResult(BaseModel):
    name: str
    ticker: str
    equity: list[EquityPoint]
    metrics: StrategyMetrics


class BacktestResponse(BaseModel):
    results: dict[str, StrategyResult]
    buy_hold_equity: list[EquityPoint]
    benchmarks: dict[str, BenchmarkResult] | None = None
    run_info: dict[str, Any] | None = None
    data_info: dict[str, Any]
    warnings: list[str] = Field(default_factory=list)
    run_quality: dict[str, Any] | None = None


class ConfigInfo(BaseModel):
    name: str
    path: str
    display_name: str
    strategies: list[str] = Field(default_factory=list)


__all__ = [
    "BacktestRequest",
    "BacktestResponse",
    "BenchmarkResult",
    "ConfigInfo",
    "EquityPoint",
    "ExecutionEvent",
    "ExecutionSummary",
    "StrategyMetrics",
    "StrategyResult",
    "Trade",
]

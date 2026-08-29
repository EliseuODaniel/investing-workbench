"""Strict, context-bounded contracts for the MCP interface."""

from __future__ import annotations

from datetime import date
from typing import Annotated, Any, Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator

DateString = Annotated[str, Field(pattern=r"^\d{4}-\d{2}-\d{2}$")]
Identifier = Annotated[
    str,
    Field(min_length=1, max_length=160, pattern=r"^[A-Za-z0-9^][A-Za-z0-9_.:^+-]*$"),
]


class StrictMcpModel(BaseModel):
    """Base contract that rejects misspelled or unsupported tool arguments."""

    model_config = ConfigDict(extra="forbid")


class DecisionProfileInput(StrictMcpModel):
    objective: Literal["balanced", "reserve", "real_return", "income", "growth", "retirement"] = (
        "balanced"
    )
    horizon_years: int = Field(default=5, ge=1, le=40)
    liquidity_need: Literal["daily", "monthly", "long_term"] = "monthly"
    mark_to_market_tolerance: Literal["low", "medium", "high"] = "medium"
    tax_view: Literal["gross", "net", "both"] = "gross"
    monthly_income_target: float = Field(default=0.0, ge=0.0, le=1_000_000_000.0)


class PortfolioComponentInput(StrictMcpModel):
    component_id: Identifier
    weight: float = Field(gt=0.0, le=1.0)


class CustomPortfolioInput(StrictMcpModel):
    portfolio_id: Identifier | None = None
    label: str = Field(min_length=1, max_length=120)
    description: str | None = Field(default=None, max_length=500)
    rebalance_frequency: Literal["monthly"] = "monthly"
    components: list[PortfolioComponentInput] = Field(min_length=1, max_length=20)

    @model_validator(mode="after")
    def require_normalized_weights(self) -> CustomPortfolioInput:
        total = sum(component.weight for component in self.components)
        if abs(total - 1.0) > 1e-6:
            raise ValueError("custom portfolio component weights must sum to 1.0")
        return self


class CompareInvestmentsInput(StrictMcpModel):
    asset_ids: list[Identifier] = Field(default_factory=list, max_length=12)
    custom_portfolios: list[CustomPortfolioInput] = Field(default_factory=list, max_length=5)
    start_date: DateString = "2021-01-01"
    end_date: DateString | None = None
    initial_capital: float = Field(default=10_000.0, gt=0.0, le=1_000_000_000_000.0)
    monthly_contribution: float = Field(default=0.0, ge=0.0, le=1_000_000_000.0)
    benchmark_ids: list[Identifier] = Field(default_factory=lambda: ["selic_cash"], max_length=5)
    fixed_income_study_mode: Literal["auto", "index_duration", "retail_treasury", "both"] = "auto"
    fixed_income_tax_treatment: Literal["gross", "net", "both"] = "gross"
    fixed_income_window_frequency: Literal["monthly", "daily"] = "monthly"
    decision_profile: DecisionProfileInput = Field(default_factory=DecisionProfileInput)

    @model_validator(mode="after")
    def validate_study(self) -> CompareInvestmentsInput:
        if not self.asset_ids and not self.custom_portfolios:
            raise ValueError("provide at least one asset_id or custom_portfolio")
        component_count = sum(len(portfolio.components) for portfolio in self.custom_portfolios)
        if component_count > 25:
            raise ValueError("custom portfolios may reference at most 25 components in total")
        _validate_date_window(self.start_date, self.end_date)
        return self


class RankInvestmentsInput(StrictMcpModel):
    preset_id: Identifier = "first_steps"
    asset_ids: list[Identifier] = Field(default_factory=list, max_length=25)
    start_date: DateString = "2021-01-01"
    end_date: DateString | None = None
    initial_capital: float = Field(default=10_000.0, gt=0.0, le=1_000_000_000_000.0)
    monthly_contribution: float = Field(default=0.0, ge=0.0, le=1_000_000_000.0)
    benchmark_ids: list[Identifier] = Field(default_factory=lambda: ["selic_cash"], max_length=5)
    decision_profile: DecisionProfileInput = Field(default_factory=DecisionProfileInput)

    @model_validator(mode="after")
    def validate_study(self) -> RankInvestmentsInput:
        _validate_date_window(self.start_date, self.end_date)
        return self


class BacktestJobInput(StrictMcpModel):
    config_path: str = Field(default="configs/martingale.yaml", min_length=1, max_length=240)
    strategies: list[str] | None = Field(default=None, max_length=10)
    start_date: DateString | None = None
    end_date: DateString | None = None
    initial_capital: float | None = Field(default=None, gt=0.0, le=1_000_000_000_000.0)
    idempotency_key: str = Field(min_length=8, max_length=200, pattern=r"^[A-Za-z0-9_.:-]+$")

    @model_validator(mode="after")
    def validate_study(self) -> BacktestJobInput:
        _validate_date_window(self.start_date, self.end_date)
        if self.strategies is not None:
            if not self.strategies:
                raise ValueError("strategies cannot be an empty list")
            if any(not item.strip() or len(item) > 120 for item in self.strategies):
                raise ValueError("each strategy must contain between 1 and 120 characters")
        return self


class InstrumentSummary(StrictMcpModel):
    instrument_id: str
    ticker: str | None = None
    label: str
    description: str | None = None
    category_id: str | None = None
    category_label: str | None = None
    risk_label: str | None = None
    region_label: str | None = None
    source_kind: str | None = None


class ConfigSummary(StrictMcpModel):
    name: str
    path: str
    display_name: str
    strategies: list[str] = Field(default_factory=list)


class SystemStatusOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    status: str
    checked_at: str | None = None
    counts: dict[str, Any]
    job_runtime: dict[str, Any]
    latest: dict[str, str | None]
    available_configs: list[ConfigSummary]
    warnings: list[str]
    disclaimer: str


class InvestmentSearchOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    generated_at: str | None = None
    query: dict[str, Any]
    total_matches: int
    returned_matches: int
    instruments: list[InstrumentSummary]
    presets: list[dict[str, Any]]
    categories: list[dict[str, Any]]
    sources: list[dict[str, Any]]
    truncated: bool


class InvestmentResultSummary(StrictMcpModel):
    rank: int
    instrument_id: str
    label: str
    category_label: str | None = None
    risk_label: str | None = None
    source_kind: str | None = None
    invested_total: float
    final_value: float
    final_value_net: float
    final_value_real: float
    final_value_real_net: float
    total_return_on_invested: float
    cagr: float
    real_cagr: float
    real_cagr_net: float
    annual_volatility: float
    max_drawdown: float
    availability_start: str | None = None
    availability_end: str | None = None


class InvestmentComparisonOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    generated_at: str | None = None
    request: dict[str, Any]
    results: list[InvestmentResultSummary]
    benchmarks: list[InvestmentResultSummary]
    leaders: dict[str, dict[str, Any] | None]
    study_quality: dict[str, Any]
    methodology: dict[str, Any]
    assumptions: list[Any]
    data_sources: list[dict[str, Any]]
    warnings: list[str]
    warning_count: int
    warnings_truncated: bool
    omitted_sections: list[str]
    reproduction_command: str
    disclaimer: str


class MarketRankingSummary(StrictMcpModel):
    ranking_id: str
    label: str
    metric_label: str | None = None
    methodology: str | None = None
    rows: list[dict[str, Any]]


class MarketRankingsOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    generated_at: str | None = None
    request: dict[str, Any]
    title: str
    universe_label: str | None = None
    as_of_date: str | None = None
    rankings: list[MarketRankingSummary]
    screeners: list[dict[str, Any]]
    warnings: list[str]
    warning_count: int
    reproduction_command: str
    disclaimer: str


class DatasetSummaryOutput(StrictMcpModel):
    dataset_id: str
    name: str
    format: str | None = None
    category: str | None = None
    row_count: int | None = None
    start_timestamp: str | None = None
    end_timestamp: str | None = None
    last_modified: str | None = None
    refresh_due: bool = False
    data_fingerprint: str | None = None
    resource_uri: str


class DatasetListOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    total_matches: int
    returned_matches: int
    datasets: list[DatasetSummaryOutput]
    truncated: bool


class DatasetDetailOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    dataset: dict[str, Any]
    preview_rows: list[dict[str, Any]]
    validation: dict[str, Any]
    validation_warnings: list[str]
    provenance: dict[str, Any]
    resource_uri: str


class RunListItem(StrictMcpModel):
    run_id: str
    created_at: str | None = None
    config_path: str | None = None
    strategy_names: list[str] = Field(default_factory=list)
    benchmark_names: list[str] = Field(default_factory=list)
    data_fingerprint: str | None = None
    run_quality: dict[str, Any] | None = None
    manifest_resource_uri: str
    result_resource_uri: str


class RunListOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    total_matches: int
    returned_matches: int
    runs: list[RunListItem]
    truncated: bool


class StrategyResultSummary(StrictMcpModel):
    strategy_name: str
    metrics: dict[str, Any]
    trade_count: int
    warning_count: int


class RunDetailOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    manifest: RunListItem
    strategies: list[StrategyResultSummary]
    data_info: dict[str, Any]
    run_info: dict[str, Any]
    run_quality: dict[str, Any] | None = None
    warnings: list[str]
    warning_count: int
    integrity: dict[str, Any]
    manifest_resource_uri: str
    result_resource_uri: str
    disclaimer: str


class BacktestJobOutput(StrictMcpModel):
    schema_version: Literal["investing-workbench.mcp.v1"] = "investing-workbench.mcp.v1"
    job_id: str
    status: str
    created_at: str | None = None
    updated_at: str | None = None
    progress: dict[str, Any]
    attempt_count: int
    run_id: str | None = None
    result_available: bool
    error: str | None = None
    job_resource_uri: str
    result_resource_uri: str | None = None
    next_action: str


def _validate_date_window(start_date: str | None, end_date: str | None) -> None:
    if start_date is None or end_date is None:
        return
    if date.fromisoformat(start_date) > date.fromisoformat(end_date):
        raise ValueError("start_date must be on or before end_date")

"""Strict input contracts owned by the command-line boundary."""

from __future__ import annotations

from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator


class InvestmentDecisionProfileInput(BaseModel):
    model_config = ConfigDict(extra="forbid")

    objective: Literal["balanced", "reserve", "real_return", "income", "growth", "retirement"] = (
        "balanced"
    )
    horizon_years: int = Field(default=5, ge=1, le=40)
    liquidity_need: Literal["daily", "monthly", "long_term"] = "monthly"
    mark_to_market_tolerance: Literal["low", "medium", "high"] = "medium"
    tax_view: Literal["gross", "net", "both"] = "gross"
    monthly_income_target: float = Field(default=0.0, ge=0.0)


class InvestmentPortfolioComponentInput(BaseModel):
    model_config = ConfigDict(extra="forbid")

    component_id: str = Field(min_length=1)
    weight: float = Field(gt=0.0)


class InvestmentCustomPortfolioInput(BaseModel):
    model_config = ConfigDict(extra="forbid")

    portfolio_id: str | None = None
    label: str = Field(min_length=1)
    description: str | None = None
    rebalance_frequency: Literal["monthly"] = "monthly"
    components: list[InvestmentPortfolioComponentInput] = Field(min_length=1)


DateString = Annotated[str, Field(pattern=r"^\d{4}-\d{2}-\d{2}$")]


class InvestmentCompareInput(BaseModel):
    """Validated file/direct input passed to the comparison application service."""

    model_config = ConfigDict(extra="forbid")

    asset_ids: list[str] = Field(default_factory=list)
    custom_portfolios: list[InvestmentCustomPortfolioInput] = Field(default_factory=list)
    start_date: DateString = "2021-01-01"
    end_date: DateString | None = None
    initial_capital: float = Field(default=10000.0, gt=0.0)
    monthly_contribution: float = Field(default=0.0, ge=0.0)
    benchmark_ids: list[str] = Field(default_factory=lambda: ["selic_cash"])
    fixed_income_study_mode: Literal["auto", "index_duration", "retail_treasury", "both"] = "auto"
    fixed_income_tax_treatment: Literal["gross", "net", "both"] = "gross"
    fixed_income_window_frequency: Literal["monthly", "daily"] = "monthly"
    decision_profile: InvestmentDecisionProfileInput = Field(
        default_factory=InvestmentDecisionProfileInput
    )
    force_download: bool = False

    @model_validator(mode="after")
    def require_comparison_candidate(self) -> InvestmentCompareInput:
        if not self.asset_ids and not self.custom_portfolios:
            raise ValueError("Informe asset_ids ou custom_portfolios.")
        return self

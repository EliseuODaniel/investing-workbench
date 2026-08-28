"""Pluggable, auditable execution-cost models."""

from __future__ import annotations

import math
from dataclasses import dataclass
from enum import StrEnum

from .models import OrderSide


class ExecutionCostModelName(StrEnum):
    """Supported execution-cost model identifiers."""

    FIXED = "fixed"
    SQUARE_ROOT = "square_root"


@dataclass(frozen=True, slots=True)
class ExecutionCostContext:
    """Information available when an order is priced."""

    side: OrderSide
    reference_price: float
    quantity: float
    market_volume: float | None
    trailing_volatility: float | None


@dataclass(frozen=True, slots=True)
class ExecutionCostBreakdown:
    """Per-unit adverse execution costs expressed in price units."""

    fill_price: float
    base_slippage: float
    half_spread: float
    market_impact: float
    participation_rate: float | None
    volatility_used: float | None
    used_fallback: bool = False

    @property
    def total_slippage(self) -> float:
        return self.base_slippage + self.half_spread + self.market_impact


@dataclass(frozen=True, slots=True)
class ExecutionCostParameters:
    """Validated parameters shared by the fixed and square-root models."""

    model: ExecutionCostModelName = ExecutionCostModelName.FIXED
    buy_slippage: float = 0.0
    sell_slippage: float = 0.0
    spread_bps: float = 0.0
    impact_coefficient: float = 0.5
    impact_fallback_bps: float = 10.0
    max_impact_bps: float = 500.0
    default_daily_volatility: float = 0.02

    def __post_init__(self) -> None:
        non_negative = {
            "buy_slippage": self.buy_slippage,
            "sell_slippage": self.sell_slippage,
            "spread_bps": self.spread_bps,
            "impact_coefficient": self.impact_coefficient,
            "impact_fallback_bps": self.impact_fallback_bps,
            "max_impact_bps": self.max_impact_bps,
            "default_daily_volatility": self.default_daily_volatility,
        }
        for name, value in non_negative.items():
            if not math.isfinite(value) or value < 0:
                raise ValueError(f"{name} must be a finite non-negative number")
        if self.buy_slippage > 1 or self.sell_slippage > 1:
            raise ValueError("per-side slippage must not exceed 100%")
        for name, value in {
            "spread_bps": self.spread_bps,
            "impact_fallback_bps": self.impact_fallback_bps,
            "max_impact_bps": self.max_impact_bps,
        }.items():
            if value > 10_000:
                raise ValueError(f"{name} must not exceed 10,000 basis points")
        if self.impact_coefficient > 100:
            raise ValueError("impact_coefficient must not exceed 100")
        if self.default_daily_volatility > 10:
            raise ValueError("default_daily_volatility must not exceed 10")


class ExecutionCostModel:
    """Calculate an adverse fill price without mutating engine state."""

    def __init__(self, parameters: ExecutionCostParameters) -> None:
        self.parameters = parameters

    def quote(self, context: ExecutionCostContext) -> ExecutionCostBreakdown:
        if context.reference_price <= 0 or not math.isfinite(context.reference_price):
            raise ValueError("reference_price must be a finite positive number")
        base_rate = (
            self.parameters.buy_slippage
            if context.side == OrderSide.BUY
            else self.parameters.sell_slippage
        )
        base_slippage = context.reference_price * base_rate
        half_spread = context.reference_price * self.parameters.spread_bps / 20_000.0
        market_impact = 0.0
        participation: float | None = None
        volatility_used: float | None = None
        used_fallback = False

        if self.parameters.model == ExecutionCostModelName.SQUARE_ROOT:
            volume = context.market_volume
            if volume is not None and volume > 0 and context.quantity > 0:
                participation = max(context.quantity / volume, 0.0)
                volatility_used = (
                    context.trailing_volatility
                    if context.trailing_volatility is not None
                    and context.trailing_volatility > 0
                    and math.isfinite(context.trailing_volatility)
                    else self.parameters.default_daily_volatility
                )
                impact_rate = (
                    self.parameters.impact_coefficient * volatility_used * math.sqrt(participation)
                )
                impact_rate = min(impact_rate, self.parameters.max_impact_bps / 10_000.0)
                market_impact = context.reference_price * impact_rate
            else:
                used_fallback = True
                market_impact = (
                    context.reference_price * self.parameters.impact_fallback_bps / 10_000.0
                )

        adverse_cost = base_slippage + half_spread + market_impact
        direction = 1.0 if context.side == OrderSide.BUY else -1.0
        fill_price = context.reference_price + direction * adverse_cost
        if fill_price <= 0:
            raise ValueError("execution costs produced a non-positive fill price")
        return ExecutionCostBreakdown(
            fill_price=fill_price,
            base_slippage=base_slippage,
            half_spread=half_spread,
            market_impact=market_impact,
            participation_rate=participation,
            volatility_used=volatility_used,
            used_fallback=used_fallback,
        )


__all__ = [
    "ExecutionCostBreakdown",
    "ExecutionCostContext",
    "ExecutionCostModel",
    "ExecutionCostModelName",
    "ExecutionCostParameters",
]

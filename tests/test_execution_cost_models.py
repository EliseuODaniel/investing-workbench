"""Execution-cost model behavior and engine audit receipts."""

from __future__ import annotations

import math

import pandas as pd
import pytest

from src.investing_workbench.domain.backtest import BacktestCoreEngine
from src.investing_workbench.domain.execution import (
    ExecutionCostContext,
    ExecutionCostModel,
    ExecutionCostModelName,
    ExecutionCostParameters,
    OrderSide,
)


def test_fixed_model_preserves_legacy_per_side_slippage() -> None:
    model = ExecutionCostModel(
        ExecutionCostParameters(
            model=ExecutionCostModelName.FIXED,
            buy_slippage=0.001,
            sell_slippage=0.002,
        )
    )

    buy = model.quote(ExecutionCostContext(OrderSide.BUY, 100.0, 10.0, 1_000.0, 0.02))
    sell = model.quote(ExecutionCostContext(OrderSide.SELL, 100.0, 10.0, 1_000.0, 0.02))

    assert buy.fill_price == pytest.approx(100.1)
    assert sell.fill_price == pytest.approx(99.8)
    assert buy.market_impact == 0.0
    assert buy.half_spread == 0.0


def test_square_root_model_uses_spread_volatility_and_participation() -> None:
    model = ExecutionCostModel(
        ExecutionCostParameters(
            model=ExecutionCostModelName.SQUARE_ROOT,
            buy_slippage=0.001,
            spread_bps=20.0,
            impact_coefficient=0.5,
        )
    )

    quote = model.quote(ExecutionCostContext(OrderSide.BUY, 100.0, 100.0, 1_000.0, 0.02))

    expected_impact = 100.0 * 0.5 * 0.02 * math.sqrt(0.1)
    assert quote.participation_rate == pytest.approx(0.1)
    assert quote.base_slippage == pytest.approx(0.1)
    assert quote.half_spread == pytest.approx(0.1)
    assert quote.market_impact == pytest.approx(expected_impact)
    assert quote.fill_price == pytest.approx(100.2 + expected_impact)
    assert quote.used_fallback is False


def test_engine_persists_market_impact_breakdown() -> None:
    class BuyOnce:
        bought = False

        def on_bar(self, row: pd.Series, engine: BacktestCoreEngine) -> None:
            if not self.bought:
                engine.buy(pd.Timestamp(row.name), float(row["Open"]), 100.0)
                self.bought = True

    data = pd.DataFrame(
        {
            "Open": [100.0, 101.0],
            "High": [102.0, 103.0],
            "Low": [99.0, 100.0],
            "Close": [101.0, 102.0],
            "Volume": [1_000.0, 1_000.0],
        },
        index=pd.to_datetime(["2024-01-02", "2024-01-03"]),
    )
    engine = BacktestCoreEngine(
        initial_cash=100_000.0,
        close_positions_at_end=False,
        execution_cost_model="square_root",
        spread_bps=10.0,
        impact_coefficient=0.5,
        max_volume_participation=0.2,
    )

    result = engine.run(data, BuyOnce())
    event = result["execution_log"][0]

    assert event["execution_cost_model"] == "square_root"
    assert event["participation_rate"] == pytest.approx(0.1)
    assert event["market_impact"] > 0
    assert result["execution_summary"]["market_impact_cost_total"] > 0
    assert result["execution_summary"]["impact_fallback_count"] == 0
    assert any("bar-based sensitivity" in warning for warning in result["warnings"])


def test_square_root_budget_solver_never_exceeds_available_cash() -> None:
    engine = BacktestCoreEngine(
        execution_cost_model="square_root",
        spread_bps=20.0,
        impact_coefficient=0.7,
    )

    quantity = engine.quantity_for_buy_budget(100.0, 10_000.0)
    total = engine.estimate_buy_total_cost(100.0, quantity)

    assert quantity > 0
    assert total <= 10_000.0 + 1e-8


def test_multiple_orders_share_one_bar_liquidity_and_impact_budget() -> None:
    class BuyTwice:
        completed = False

        def on_bar(self, row: pd.Series, engine: BacktestCoreEngine) -> None:
            if self.completed:
                return
            timestamp = pd.Timestamp(row.name)
            engine.buy(timestamp, float(row["Open"]), 80.0, market_volume=1_000.0)
            engine.buy(timestamp, float(row["Open"]), 80.0, market_volume=1_000.0)
            self.completed = True

    data = pd.DataFrame(
        {
            "Open": [100.0, 101.0],
            "High": [102.0, 103.0],
            "Low": [99.0, 100.0],
            "Close": [101.0, 102.0],
            "Volume": [1_000.0, 1_000.0],
        },
        index=pd.to_datetime(["2024-01-02", "2024-01-03"]),
    )
    engine = BacktestCoreEngine(
        initial_cash=100_000.0,
        close_positions_at_end=False,
        execution_cost_model="square_root",
        max_volume_participation=0.1,
    )

    result = engine.run(data, BuyTwice())
    fills = [event for event in result["execution_log"] if event["filled_quantity"] > 0]

    assert [event["filled_quantity"] for event in fills] == [80.0, 20.0]
    assert fills[1]["participation_rate"] == pytest.approx(0.1)

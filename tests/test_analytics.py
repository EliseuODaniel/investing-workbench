"""Tests for the refactored analytics layer."""

from __future__ import annotations

import pandas as pd
import pytest

from src.investing_workbench.analytics import MetricsService


def test_metrics_service_composes_analyzers() -> None:
    service = MetricsService()
    dates = pd.date_range("2024-01-01", periods=4, freq="D")
    equity = pd.Series([10000.0, 10200.0, 10100.0, 10500.0], index=dates)
    trades = pd.DataFrame(
        [
            {
                "action": "BUY",
                "price": 100.0,
                "quantity": 1.0,
                "cost": 100.0,
                "timestamp": dates[0],
            },
            {
                "action": "SELL",
                "price": 110.0,
                "quantity": 1.0,
                "cost": 100.0,
                "pnl": 10.0,
                "layer": 1,
                "timestamp": dates[1],
            },
        ]
    )

    metrics = service.calculate(equity=equity, trades=trades, initial_capital=10000.0)

    assert metrics["total_return"] == 0.05
    assert metrics["total_trades"] == 2
    assert "mar_ratio" in metrics
    assert "layer_pnl" in metrics


def test_compare_does_not_invent_a_constant_benchmark() -> None:
    service = MetricsService()
    dates = pd.date_range("2024-01-01", periods=15, freq="D")
    equity = pd.Series([10000.0 + (index * 100.0) for index in range(15)], index=dates)

    comparison = service.compare(
        results={
            "strategy": {
                "equity": pd.DataFrame({"equity": equity}),
                "trades": pd.DataFrame(),
                "start_price": 100.0,
                "end_price": 120.0,
            }
        },
        initial_capital=10000.0,
    )

    assert comparison.iloc[0]["beta"] is None
    assert comparison.iloc[0]["alpha"] is None


def test_compare_uses_an_explicit_benchmark_equity_curve() -> None:
    service = MetricsService()
    dates = pd.date_range("2024-01-01", periods=15, freq="D")
    benchmark_returns = pd.Series(
        [0.0] + [0.001 + (index * 0.0001) for index in range(14)],
        index=dates,
    )
    strategy_returns = benchmark_returns * 1.5
    benchmark = 10000.0 * (1.0 + benchmark_returns).cumprod()
    equity = 10000.0 * (1.0 + strategy_returns).cumprod()

    comparison = service.compare(
        results={
            "strategy": {
                "equity": pd.DataFrame({"equity": equity}),
                "trades": pd.DataFrame(),
                "benchmark_equity": benchmark,
            }
        },
        initial_capital=10000.0,
    )

    assert comparison.iloc[0]["beta"] == pytest.approx(1.5)
    assert comparison.iloc[0]["alpha"] == pytest.approx(0.0, abs=1e-12)

from pathlib import Path

import pandas as pd
import pytest

from src.investing_workbench.application.runs.serializers import (
    RunResponseSerializer,
    build_config_info,
)


def test_build_config_info_accepts_list_strategy_configs() -> None:
    config = build_config_info(
        Path("configs/sample.yaml"),
        {"name": "Sample", "strategies": [{"name": "Buy & Hold"}, {"name": "Momentum"}]},
    )

    assert config.name == "sample"
    assert config.display_name == "Sample"
    assert config.strategies == ["Buy & Hold", "Momentum"]


def test_build_config_info_accepts_optimization_strategy_maps() -> None:
    config = build_config_info(
        Path("configs/optimization_simple_martingale.yaml"),
        {
            "strategies": {
                "Simple Martingale": {"base_bet": {"values": [250.0, 500.0]}},
                "Risk-Cap Martingale": {"max_layers": {"start": 2, "stop": 4}},
            }
        },
    )

    assert config.name == "optimization_simple_martingale"
    assert config.display_name == "optimization_simple_martingale"
    assert config.strategies == ["Simple Martingale", "Risk-Cap Martingale"]


def test_buy_hold_curve_uses_total_return_and_real_cash_balance() -> None:
    data = pd.DataFrame(
        {
            "Close": [100.0, 50.0, 60.0],
            "Dividends": [0.0, 1.0, 0.0],
            "Stock Splits": [0.0, 2.0, 0.0],
        },
        index=pd.to_datetime(["2024-01-02", "2024-01-03", "2024-01-04"]),
    )

    curve = RunResponseSerializer().build_buy_hold_curve(data, 1000.0)

    assert [point.cash for point in curve] == pytest.approx([0.0, 20.0, 20.0])
    assert [point.equity for point in curve] == pytest.approx([1000.0, 1020.0, 1220.0])


def test_buy_hold_curve_rejects_non_positive_first_close() -> None:
    data = pd.DataFrame(
        {"Close": [0.0], "Dividends": [0.0], "Stock Splits": [0.0]},
        index=pd.to_datetime(["2024-01-02"]),
    )

    with pytest.raises(ValueError, match="first close"):
        RunResponseSerializer().build_buy_hold_curve(data, 1000.0)

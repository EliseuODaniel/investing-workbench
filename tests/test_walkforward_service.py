"""Tests for walk-forward validation."""

from __future__ import annotations

from pathlib import Path

import pandas as pd

from src.config import AppConfig, BacktestConfig, StrategyConfig
from src.investing_workbench.application.walkforward import WalkForwardValidationService
from src.investing_workbench.application.walkforward import service as service_module
from src.investing_workbench.domain.walkforward import WalkForwardRequest
from src.investing_workbench.infrastructure.persistence import LocalWalkForwardRepository


def test_walkforward_execution_persists_results(tmp_path: Path) -> None:
    repository = LocalWalkForwardRepository(base_dir=tmp_path / "walkforward")
    service = WalkForwardValidationService(repository=repository)

    result = service.execute(
        WalkForwardRequest(
            config_path="configs/test.yaml",
            strategy_names=["Simple Martingale"],
            train_window_days=45,
            test_window_days=20,
            step_days=20,
        )
    )

    manifest = repository.get_manifest(result.walkforward_id)
    persisted_results = repository.get_results(result.walkforward_id)

    assert result.window_count > 0
    assert manifest["walkforward_id"] == result.walkforward_id
    assert manifest["window_count"] == result.window_count
    assert len(persisted_results["results"]) == result.window_count
    assert persisted_results["strategy_summaries"][0]["strategy_name"] == "Simple Martingale"


def test_walkforward_requires_enough_data(tmp_path: Path) -> None:
    repository = LocalWalkForwardRepository(base_dir=tmp_path / "walkforward")
    service = WalkForwardValidationService(repository=repository)

    try:
        service.execute(
            WalkForwardRequest(
                config_path="configs/test.yaml",
                strategy_names=["Simple Martingale"],
                train_window_days=500,
                test_window_days=50,
                step_days=25,
            )
        )
    except ValueError as exc:
        assert "Not enough data" in str(exc)
    else:
        raise AssertionError("Expected walk-forward execution to fail with oversized windows")


def test_walkforward_passes_the_same_execution_cost_contract(monkeypatch) -> None:
    captured: dict[str, object] = {}

    class FakeEngine:
        def __init__(self, **kwargs) -> None:
            captured.update(kwargs)

        def run(self, data, strategy):
            return {
                "equity": pd.DataFrame(
                    {"equity": [1_000.0, 1_001.0], "cash": [1_000.0, 1_001.0]},
                    index=data.index,
                ),
                "trades": pd.DataFrame(),
                "total_interest_earned": 0.0,
            }

    monkeypatch.setattr(service_module, "BacktestEngine", FakeEngine)
    config = AppConfig(
        backtest=BacktestConfig(
            initial_capital=1_000.0,
            fee_rate=0.001,
            fixed_fee=2.0,
            buy_slippage=0.002,
            sell_slippage=0.003,
            max_volume_participation=0.05,
            allow_partial_fills=False,
            min_fill_quantity=0.1,
        ),
        strategies=[],
    )
    strategy_config = StrategyConfig(
        name="Simple Martingale",
        class_path="strategies.martingale_fixed.MartingaleFixedStrategy",
        parameters={},
    )
    data = pd.DataFrame(
        {
            "Open": [100.0, 101.0],
            "High": [101.0, 102.0],
            "Low": [99.0, 100.0],
            "Close": [100.0, 101.0],
            "Volume": [1_000.0, 1_000.0],
        },
        index=pd.date_range("2024-01-01", periods=2, freq="D"),
    )

    WalkForwardValidationService()._evaluate_strategy(config, strategy_config, data)

    assert captured["fee_rate"] == 0.001
    assert captured["fixed_fee"] == 2.0
    assert captured["buy_slippage"] == 0.002
    assert captured["sell_slippage"] == 0.003
    assert captured["max_volume_participation"] == 0.05
    assert captured["allow_partial_fills"] is False
    assert captured["min_fill_quantity"] == 0.1


def test_walkforward_marks_strategy_selected_only_from_train_metrics(tmp_path: Path) -> None:
    repository = LocalWalkForwardRepository(base_dir=tmp_path / "walkforward")
    service = WalkForwardValidationService(repository=repository)

    result = service.execute(
        WalkForwardRequest(
            config_path="configs/test.yaml",
            strategy_names=["Simple Martingale"],
            train_window_days=45,
            test_window_days=20,
            step_days=20,
        )
    )

    assert result.validation_kind == "rolling_fixed_parameter_oos"
    assert all(window.selected_on_train for window in result.results)
    assert result.selected_strategy_summary()["window_count"] == result.window_count
    assert result.warnings

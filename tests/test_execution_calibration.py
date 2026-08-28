"""Observed-fill calibration and chronological holdout validation."""

from __future__ import annotations

import math
from pathlib import Path

import pandas as pd
import pytest

from src.config import BacktestConfig
from src.investing_workbench.application.execution import ExecutionCalibrationService


def _fills(path: Path, count: int = 60) -> None:
    rows = []
    for index in range(count):
        side = "buy" if index % 2 == 0 else "sell"
        reference_price = 100.0 + index * 0.1
        quantity = 100.0 + index * 2.0
        market_volume = 10_000.0 + index * 100.0
        volatility = 0.015 + (index % 7) * 0.001
        participation = quantity / market_volume
        adverse_rate = 0.001 + 0.4 * volatility * math.sqrt(participation)
        fill_price = reference_price * (1.0 + adverse_rate if side == "buy" else 1.0 - adverse_rate)
        rows.append(
            {
                "timestamp": pd.Timestamp("2025-01-01", tz="UTC") + pd.Timedelta(days=index),
                "side": side,
                "reference_price": reference_price,
                "fill_price": fill_price,
                "quantity": quantity,
                "market_volume": market_volume,
                "trailing_volatility": volatility,
            }
        )
    pd.DataFrame(rows).to_csv(path, index=False)


def test_calibration_recovers_cost_parameters_and_beats_fixed_holdout(tmp_path: Path) -> None:
    fills_path = tmp_path / "fills.csv"
    profile_path = tmp_path / "execution-profile.json"
    _fills(fills_path)
    service = ExecutionCalibrationService()

    profile = service.calibrate(fills_path=fills_path, output_path=profile_path)
    loaded = service.load_profile(profile_path)
    config = BacktestConfig()
    service.apply_profile(config, loaded)

    assert profile["parameters"]["spread_bps"] == pytest.approx(20.0, abs=1e-4)
    assert profile["parameters"]["impact_coefficient"] == pytest.approx(0.4, abs=1e-5)
    assert profile["validation"]["beats_fixed_baseline"] is True
    assert profile["validation"]["holdout_mae_bps"] == pytest.approx(0.0, abs=1e-6)
    assert config.execution_cost_model == "square_root"
    assert config.spread_bps == pytest.approx(20.0, abs=1e-4)
    assert loaded["profile_sha256"]


def test_calibration_rejects_too_few_valid_fills(tmp_path: Path) -> None:
    fills_path = tmp_path / "fills.csv"
    _fills(fills_path, count=10)

    with pytest.raises(ValueError, match="at least 30"):
        ExecutionCalibrationService().calibrate(fills_path=fills_path)


def test_calibration_refuses_to_overwrite_an_existing_profile(tmp_path: Path) -> None:
    fills_path = tmp_path / "fills.csv"
    profile_path = tmp_path / "execution-profile.json"
    _fills(fills_path)
    profile_path.write_text("existing", encoding="utf-8")

    with pytest.raises(FileExistsError, match="already exists"):
        ExecutionCalibrationService().calibrate(
            fills_path=fills_path,
            output_path=profile_path,
        )

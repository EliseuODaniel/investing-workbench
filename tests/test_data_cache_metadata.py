"""Cache identity prevents cross-asset or cross-interval reuse."""

from __future__ import annotations

from pathlib import Path

import pandas as pd

from src.data import _load_cached_data, _write_cache_metadata
from src.investing_workbench.application.runs.dto import BacktestRunInput
from src.investing_workbench.application.runs.service import RunBacktestService


def test_cache_metadata_isolates_asset_and_interval(tmp_path: Path) -> None:
    path = tmp_path / "market.parquet"
    pd.DataFrame(
        {"Open": [1.0], "High": [1.0], "Low": [1.0], "Close": [1.0], "Volume": [1.0]},
        index=pd.to_datetime(["2024-01-02"]),
    ).to_parquet(path)
    _write_cache_metadata(path, data_source="PETR4.SA", interval="1h")

    matching = _load_cached_data(
        path,
        "2024-01-02",
        "2024-01-03",
        data_source="PETR4.SA",
        interval="1h",
    )
    wrong_interval = _load_cached_data(
        path,
        "2024-01-02",
        "2024-01-03",
        data_source="PETR4.SA",
        interval="1d",
    )
    wrong_asset = _load_cached_data(
        path,
        "2024-01-02",
        "2024-01-03",
        data_source="VALE3.SA",
        interval="1h",
    )

    assert matching is not None
    assert wrong_interval is None
    assert wrong_asset is None


def test_request_source_override_receives_an_isolated_cache_path() -> None:
    config = RunBacktestService()._load_config(
        BacktestRunInput(
            config_path="configs/test.yaml",
            data_source="PETR4.SA",
            data_interval="1h",
        )
    )

    assert config.backtest.cache_path == "data/petr4_sa_1h.parquet"

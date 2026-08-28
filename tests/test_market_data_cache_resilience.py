"""Stress and resilience coverage for the legacy market-data cache adapter."""

from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier, Lock
from time import sleep
from typing import Any

import pandas as pd
import pytest

from src.data import _write_cache_metadata, get_data
from src.investing_workbench.infrastructure.market_data.cache_policy import (
    assess_daily_cache_coverage,
)


def _market_frame(index: pd.DatetimeIndex, *, first_close: float = 100.0) -> pd.DataFrame:
    closes = [first_close + offset for offset in range(len(index))]
    return pd.DataFrame(
        {
            "Open": closes,
            "High": [value + 1.0 for value in closes],
            "Low": [value - 1.0 for value in closes],
            "Close": closes,
            "Adj Close": closes,
            "Volume": [1000.0] * len(index),
            "Dividends": [0.0] * len(index),
            "Stock Splits": [0.0] * len(index),
        },
        index=index,
    )


def _write_cache(path: Path, frame: pd.DataFrame, *, source: str = "BOVA11") -> None:
    frame.to_parquet(path)
    _write_cache_metadata(path, data_source=source, interval="1d")


def test_daily_cache_uses_exchange_sessions_for_holiday_boundaries(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "bova11.parquet"
    _write_cache(path, _market_frame(pd.bdate_range("2024-01-02", "2024-01-08")))
    monkeypatch.setattr(
        "src.data._download_data",
        lambda **_: pytest.fail("a complete calendar-aware cache must not download"),
    )

    result = get_data(
        start="2024-01-01",
        end="2024-01-09",
        cache_path=str(path),
        data_source="BOVA11",
    )

    assert result.index.min() == pd.Timestamp("2024-01-02")
    assert result.index.max() == pd.Timestamp("2024-01-08")
    assert result.attrs["market_data_cache"]["usage"] == "cache_hit"


def test_live_daily_cache_accepts_one_session_of_publication_lag() -> None:
    observed = pd.DatetimeIndex(["2026-08-25", "2026-08-26"])

    decision = assess_daily_cache_coverage(
        observed,
        start="2026-08-25",
        end="2026-08-28",
        asset="BOVA11",
        max_trailing_missing_sessions=1,
        now=pd.Timestamp("2026-08-28T08:00:00-03:00"),
    )

    assert decision.usable is True
    assert decision.trailing_missing_sessions == ("2026-08-27",)
    assert decision.expected_end == "2026-08-27"


def test_portfolio_component_can_reuse_cache_with_late_inception(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "new_etf.parquet"
    history = _market_frame(pd.bdate_range("2021-05-28", "2024-01-08"))
    _write_cache(path, history, source="BQUA39")
    monkeypatch.setattr(
        "src.data._download_data",
        lambda **_: pytest.fail("a known inception gap must not trigger another download"),
    )

    result = get_data(
        start="2021-01-01",
        end="2024-01-09",
        cache_path=str(path),
        data_source="BQUA39",
        allow_partial_start=True,
    )

    assert result.index.min() == pd.Timestamp("2021-05-28")
    receipt = result.attrs["market_data_cache"]
    assert receipt["usage"] == "cache_hit_partial_history"
    assert receipt["leading_missing_session_count"] > 0


def test_direct_asset_keeps_strict_start_coverage(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "new_etf.parquet"
    history = _market_frame(pd.bdate_range("2021-05-28", "2024-01-08"))
    _write_cache(path, history, source="BQUA39")
    downloads = 0

    def refresh(**_: Any) -> pd.DataFrame:
        nonlocal downloads
        downloads += 1
        return history

    monkeypatch.setattr("src.data._download_data", refresh)

    get_data(
        start="2021-01-01",
        end="2024-01-09",
        cache_path=str(path),
        data_source="BQUA39",
    )

    assert downloads == 1


def test_download_failure_uses_bounded_stale_cache_with_receipt(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "bova11.parquet"
    _write_cache(path, _market_frame(pd.bdate_range("2024-01-02", "2024-01-05")))

    def fail_download(**_: Any) -> pd.DataFrame:
        raise TimeoutError("controlled source outage")

    monkeypatch.setattr("src.data._download_data", fail_download)

    result = get_data(
        start="2024-01-01",
        end="2024-01-11",
        cache_path=str(path),
        data_source="BOVA11",
    )

    receipt = result.attrs["market_data_cache"]
    assert receipt["usage"] == "stale_if_error"
    assert receipt["observed_end"] == "2024-01-05"
    assert receipt["expected_end"] == "2024-01-10"
    assert receipt["trailing_missing_session_count"] == 3


def test_download_failure_rejects_cache_outside_stale_bound(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "bova11.parquet"
    _write_cache(path, _market_frame(pd.DatetimeIndex(["2024-01-02"])))
    monkeypatch.setattr(
        "src.data._download_data",
        lambda **_: (_ for _ in ()).throw(TimeoutError("controlled source outage")),
    )

    with pytest.raises(ValueError, match="Unable to download data"):
        get_data(
            start="2024-01-01",
            end="2024-02-01",
            cache_path=str(path),
            data_source="BOVA11",
        )


def test_concurrent_refresh_is_single_flight_and_atomic(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "bova11.parquet"
    _write_cache(path, _market_frame(pd.DatetimeIndex(["2024-01-02"])))
    refreshed = _market_frame(pd.bdate_range("2024-01-02", "2024-01-09"))
    call_count = 0
    call_guard = Lock()

    def fake_download(**_: Any) -> pd.DataFrame:
        nonlocal call_count
        with call_guard:
            call_count += 1
        sleep(0.05)
        return refreshed

    monkeypatch.setattr("src.data._download_data", fake_download)

    def load() -> int:
        return len(
            get_data(
                start="2024-01-01",
                end="2024-01-10",
                cache_path=str(path),
                data_source="BOVA11",
            )
        )

    with ThreadPoolExecutor(max_workers=12) as pool:
        row_counts = list(pool.map(lambda _: load(), range(12)))

    assert call_count == 1
    assert row_counts == [len(refreshed)] * 12
    pd.testing.assert_frame_equal(pd.read_parquet(path), refreshed, check_like=True)


def test_corrupted_cache_is_replaced_by_a_valid_atomic_refresh(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    path = tmp_path / "bova11.parquet"
    path.write_bytes(b"not a parquet file")
    _write_cache_metadata(path, data_source="BOVA11", interval="1d")
    refreshed = _market_frame(pd.bdate_range("2024-01-02", "2024-01-09"))
    monkeypatch.setattr("src.data._download_data", lambda **_: refreshed)

    result = get_data(
        start="2024-01-01",
        end="2024-01-10",
        cache_path=str(path),
        data_source="BOVA11",
    )

    assert len(result) == len(refreshed)
    pd.testing.assert_frame_equal(pd.read_parquet(path), refreshed, check_like=True)


def test_unrelated_cache_keys_refresh_in_parallel(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    rendezvous = Barrier(2)
    active = 0
    peak_active = 0
    guard = Lock()

    def fake_download(**_: Any) -> pd.DataFrame:
        nonlocal active, peak_active
        with guard:
            active += 1
            peak_active = max(peak_active, active)
        rendezvous.wait(timeout=2)
        sleep(0.05)
        with guard:
            active -= 1
        return _market_frame(pd.bdate_range("2024-01-02", "2024-01-09"))

    monkeypatch.setattr("src.data._download_data", fake_download)

    def load(source: str) -> int:
        return len(
            get_data(
                start="2024-01-01",
                end="2024-01-10",
                cache_path=str(tmp_path / f"{source.lower()}.parquet"),
                data_source=source,
            )
        )

    with ThreadPoolExecutor(max_workers=2) as pool:
        row_counts = list(pool.map(load, ["BOVA11", "IVVB11"]))

    assert peak_active == 2
    assert row_counts == [6, 6]

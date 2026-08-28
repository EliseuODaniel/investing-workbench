"""Publication-lag policies for official rates and fixed-income caches."""

from __future__ import annotations

from pathlib import Path
from typing import Any

import pandas as pd

from src.investing_workbench.application.investments.fixed_income import (
    get_or_create_fixed_income_quotes,
    save_fixed_income_quotes,
)
from src.investing_workbench.application.investments.inflation import (
    get_or_create_ipca_data,
    save_ipca_data,
)
from src.investing_workbench.infrastructure.market_data import bvmf_sessions
from src.selic import get_or_create_daily_selic_data, save_daily_selic_data


def _recent_bvmf_sessions() -> tuple[pd.Timestamp, pd.DatetimeIndex]:
    today = pd.Timestamp.now(tz="America/Sao_Paulo").tz_localize(None).normalize()
    sessions = bvmf_sessions(start=today - pd.Timedelta(days=45), end=today)
    assert len(sessions) >= 5
    return today, sessions


def test_daily_selic_accepts_one_live_unpublished_session(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    today, sessions = _recent_bvmf_sessions()
    path = tmp_path / "selic.csv"
    cached_sessions = sessions[:-1]
    save_daily_selic_data(
        pd.DataFrame({"date": cached_sessions, "rate": [0.0004] * len(cached_sessions)}),
        str(path),
    )
    monkeypatch.setattr(
        "src.selic.download_daily_selic_data",
        lambda *_args, **_kwargs: (_ for _ in ()).throw(
            AssertionError("normal publication lag must not refresh")
        ),
    )

    result = get_or_create_daily_selic_data(
        path=str(path),
        use_download=True,
        start_date=sessions[0].date().isoformat(),
        end_date=today.date().isoformat(),
    )

    assert result is not None
    assert result.attrs["market_data_cache"]["usage"] == "cache_hit_publication_lag"
    assert result.attrs["market_data_cache"]["trailing_missing_session_count"] == 1


def test_ipca_accepts_previous_month_during_live_publication_window(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    today = pd.Timestamp.now(tz="America/Sao_Paulo").tz_localize(None).normalize()
    current_period = today.to_period("M")
    periods = pd.period_range(current_period - 12, current_period - 1, freq="M")
    path = tmp_path / "ipca.csv"
    save_ipca_data(
        pd.DataFrame(
            {
                "year": [period.year for period in periods],
                "month": [period.month for period in periods],
                "rate": [0.004] * len(periods),
            }
        ),
        str(path),
    )
    monkeypatch.setattr(
        "src.investing_workbench.application.investments.inflation.download_ipca_data",
        lambda *_args, **_kwargs: (_ for _ in ()).throw(
            AssertionError("normal monthly publication lag must not refresh")
        ),
    )

    result = get_or_create_ipca_data(
        path=str(path),
        use_download=True,
        start_date=periods[0].start_time.date().isoformat(),
        end_date=today.date().isoformat(),
    )

    assert result.attrs["market_data_cache"]["missing_unit"] == "month"
    assert result.attrs["market_data_cache"]["trailing_missing_session_count"] == 1


def test_fixed_income_accepts_two_live_unpublished_sessions(
    monkeypatch: Any,
    tmp_path: Path,
) -> None:
    today, sessions = _recent_bvmf_sessions()
    cached_sessions = sessions[:-2]
    save_fixed_income_quotes(
        pd.DataFrame(
            {
                "date": cached_sessions,
                "close": [100.0 + offset for offset in range(len(cached_sessions))],
            }
        ),
        tmp_path / "cdi.csv",
    )
    monkeypatch.setattr(
        "src.investing_workbench.application.investments.fixed_income.download_fixed_income_quotes",
        lambda *_args, **_kwargs: (_ for _ in ()).throw(
            AssertionError("normal quote publication lag must not refresh")
        ),
    )

    result = get_or_create_fixed_income_quotes(
        "CDI_INDEX",
        cache_dir=tmp_path,
        use_download=True,
        start_date=sessions[0].date().isoformat(),
        end_date=today.date().isoformat(),
    )

    assert result.attrs["market_data_cache"]["usage"] == "cache_hit_publication_lag"
    assert result.attrs["market_data_cache"]["trailing_missing_session_count"] == 2

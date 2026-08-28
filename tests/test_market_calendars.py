"""Tests for canonical exchange-session handling."""

import pandas as pd

from src.investing_workbench.infrastructure.market_data.calendars import (
    bvmf_sessions,
    inspect_calendar_coverage,
)


def test_bvmf_sessions_exclude_weekends_and_brazilian_market_holidays() -> None:
    sessions = bvmf_sessions(start="2024-02-09", end="2024-02-15")

    assert pd.Timestamp("2024-02-10") not in sessions
    assert pd.Timestamp("2024-02-12") not in sessions
    assert pd.Timestamp("2024-02-13") not in sessions
    assert pd.Timestamp("2024-02-14") in sessions


def test_calendar_coverage_reports_missing_and_unexpected_sessions() -> None:
    index = pd.DatetimeIndex(["2024-02-09", "2024-02-10", "2024-02-15"])

    coverage = inspect_calendar_coverage(index, asset="BOVA11.SA")

    assert coverage.name == "BVMF"
    assert coverage.missing_sessions == ("2024-02-14",)
    assert coverage.unexpected_sessions == ("2024-02-10",)
    assert coverage.coverage_ratio == 2 / 3

"""Exchange-calendar adapter for reproducible market sessions."""

from __future__ import annotations

import re
from dataclasses import dataclass

import exchange_calendars as xcals
import pandas as pd


def calendar_name_for_asset(asset: str) -> str:
    """Resolve the exchange calendar from the logical asset identifier."""
    normalized = asset.upper()
    if any(token in normalized for token in ("BTC", "ETH", "CRYPTO")):
        return "24/7"
    if normalized.endswith("=X"):
        return "24/5"
    b3_ticker = bool(re.fullmatch(r"(?=.*[A-Z])[A-Z0-9]{4,6}\d{1,2}", normalized))
    if (
        normalized.endswith(".SA")
        or normalized
        in {
            "B3",
            "BOVA11",
            "BVSP",
            "IBOV",
            "SELIC",
            "TESOURO",
            "^BVSP",
        }
        or b3_ticker
    ):
        return "BVMF"
    return "XNYS"


def market_sessions(
    *, start: str | pd.Timestamp, end: str | pd.Timestamp, name: str
) -> pd.DatetimeIndex:
    """Return canonical exchange sessions, normalized without timezone."""
    calendar = xcals.get_calendar(name)
    return pd.DatetimeIndex(calendar.sessions_in_range(start, end)).tz_localize(None)


def bvmf_sessions(*, start: str | pd.Timestamp, end: str | pd.Timestamp) -> pd.DatetimeIndex:
    """Return actual B3/BVMF sessions for the requested inclusive period."""
    return market_sessions(start=start, end=end, name="BVMF")


@dataclass(frozen=True, slots=True)
class CalendarCoverage:
    """Observed dataset coverage against a canonical exchange calendar."""

    name: str
    expected_session_count: int
    observed_session_count: int
    missing_sessions: tuple[str, ...]
    unexpected_sessions: tuple[str, ...]

    @property
    def coverage_ratio(self) -> float:
        if self.expected_session_count == 0:
            return 1.0
        return (
            self.expected_session_count - len(self.missing_sessions)
        ) / self.expected_session_count

    def to_dict(self) -> dict[str, object]:
        return {
            "name": self.name,
            "expected_session_count": self.expected_session_count,
            "observed_session_count": self.observed_session_count,
            "coverage_ratio": self.coverage_ratio,
            "missing_session_count": len(self.missing_sessions),
            "missing_sessions": list(self.missing_sessions),
            "unexpected_session_count": len(self.unexpected_sessions),
            "unexpected_sessions": list(self.unexpected_sessions),
        }


def inspect_calendar_coverage(index: pd.Index, *, asset: str) -> CalendarCoverage:
    """Compare normalized observations with the expected asset calendar."""
    observed = pd.DatetimeIndex(index).tz_localize(None).normalize().unique().sort_values()
    name = calendar_name_for_asset(asset)
    expected = market_sessions(start=observed[0], end=observed[-1], name=name).normalize()
    missing = expected.difference(observed)
    unexpected = observed.difference(expected)
    return CalendarCoverage(
        name=name,
        expected_session_count=len(expected),
        observed_session_count=len(observed),
        missing_sessions=tuple(timestamp.date().isoformat() for timestamp in missing),
        unexpected_sessions=tuple(timestamp.date().isoformat() for timestamp in unexpected),
    )

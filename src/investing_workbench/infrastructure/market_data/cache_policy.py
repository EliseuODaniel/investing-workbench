"""Calendar-aware cache coverage and single-flight coordination."""

from __future__ import annotations

from contextlib import contextmanager
from dataclasses import dataclass
from pathlib import Path
from threading import Lock
from typing import Iterator
from weakref import WeakValueDictionary

import pandas as pd

from .calendars import calendar_name_for_asset, market_sessions

DEFAULT_PUBLICATION_LAG_SESSIONS = 1
DEFAULT_STALE_IF_ERROR_SESSIONS = 5


@dataclass(frozen=True, slots=True)
class DailyCacheCoverage:
    """Coverage decision for one daily market-data cache."""

    calendar_name: str
    usable: bool
    observed_start: str | None
    observed_end: str | None
    expected_start: str | None
    expected_end: str | None
    leading_missing_sessions: tuple[str, ...]
    trailing_missing_sessions: tuple[str, ...]

    def to_receipt(self, *, usage: str) -> dict[str, object]:
        """Serialize the decision as user-visible data provenance."""
        return {
            "usage": usage,
            "calendar_name": self.calendar_name,
            "usable": self.usable,
            "observed_start": self.observed_start,
            "observed_end": self.observed_end,
            "expected_start": self.expected_start,
            "expected_end": self.expected_end,
            "leading_missing_session_count": len(self.leading_missing_sessions),
            "leading_missing_sessions": list(self.leading_missing_sessions),
            "trailing_missing_session_count": len(self.trailing_missing_sessions),
            "trailing_missing_sessions": list(self.trailing_missing_sessions),
        }


def publication_lag_allowance(
    end: str | pd.Timestamp,
    *,
    now: pd.Timestamp | None = None,
) -> int:
    """Allow one provider-publication session only for a live-ended request."""
    now_day = _local_day(now or pd.Timestamp.now(tz="America/Sao_Paulo"))
    requested_end = _local_day(pd.Timestamp(end))
    return DEFAULT_PUBLICATION_LAG_SESSIONS if requested_end >= now_day else 0


def assess_daily_cache_coverage(
    index: pd.Index,
    *,
    start: str | pd.Timestamp,
    end: str | pd.Timestamp,
    asset: str,
    max_trailing_missing_sessions: int,
    allow_leading_missing_sessions: bool = False,
    now: pd.Timestamp | None = None,
) -> DailyCacheCoverage:
    """Assess daily coverage against expected sessions and exclusive end semantics.

    ``allow_leading_missing_sessions`` is reserved for callers that explicitly
    support instruments launched after the requested start date, such as one
    component of a model portfolio. Direct instrument comparisons keep the
    stricter default so an incomplete history cannot silently pass as complete.
    """
    calendar_name = calendar_name_for_asset(asset)
    observed = _normalized_days(index)
    if observed.empty:
        return DailyCacheCoverage(
            calendar_name=calendar_name,
            usable=False,
            observed_start=None,
            observed_end=None,
            expected_start=None,
            expected_end=None,
            leading_missing_sessions=(),
            trailing_missing_sessions=(),
        )

    start_day = _local_day(pd.Timestamp(start))
    requested_end = _local_day(pd.Timestamp(end))
    now_day = _local_day(now or pd.Timestamp.now(tz="America/Sao_Paulo"))
    effective_end_exclusive = min(requested_end, now_day)
    inclusive_end = effective_end_exclusive - pd.Timedelta(days=1)
    if inclusive_end < start_day:
        expected = pd.DatetimeIndex([])
    else:
        expected = market_sessions(
            start=start_day,
            end=inclusive_end,
            name=calendar_name,
        ).normalize()

    if expected.empty:
        return DailyCacheCoverage(
            calendar_name=calendar_name,
            usable=True,
            observed_start=_iso_day(observed.min()),
            observed_end=_iso_day(observed.max()),
            expected_start=None,
            expected_end=None,
            leading_missing_sessions=(),
            trailing_missing_sessions=(),
        )

    leading = expected[expected < observed.min()]
    trailing = expected[expected > observed.max()]
    leading_is_usable = allow_leading_missing_sessions or not len(leading)
    usable = leading_is_usable and len(trailing) <= max(0, max_trailing_missing_sessions)
    return DailyCacheCoverage(
        calendar_name=calendar_name,
        usable=usable,
        observed_start=_iso_day(observed.min()),
        observed_end=_iso_day(observed.max()),
        expected_start=_iso_day(expected.min()),
        expected_end=_iso_day(expected.max()),
        leading_missing_sessions=tuple(_iso_day(item) for item in leading),
        trailing_missing_sessions=tuple(_iso_day(item) for item in trailing),
    )


_registry_guard = Lock()
_cache_locks: WeakValueDictionary[str, Lock] = WeakValueDictionary()


@contextmanager
def cache_key_lock(path: str | Path) -> Iterator[None]:
    """Serialize one cache refresh while allowing unrelated assets in parallel."""
    key = str(Path(path).resolve())
    with _registry_guard:
        lock = _cache_locks.get(key)
        if lock is None:
            lock = Lock()
            _cache_locks[key] = lock
    with lock:
        yield


def _normalized_days(index: pd.Index) -> pd.DatetimeIndex:
    normalized = pd.DatetimeIndex(index)
    if normalized.tz is not None:
        normalized = normalized.tz_localize(None)
    return normalized.normalize().unique().sort_values()


def _local_day(value: pd.Timestamp) -> pd.Timestamp:
    timestamp = pd.Timestamp(value)
    if timestamp.tzinfo is not None:
        timestamp = timestamp.tz_convert("America/Sao_Paulo").tz_localize(None)
    return timestamp.normalize()


def _iso_day(value: pd.Timestamp) -> str:
    return pd.Timestamp(value).date().isoformat()

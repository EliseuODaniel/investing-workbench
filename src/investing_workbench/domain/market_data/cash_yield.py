"""Domain contracts and deterministic lookups for cash-yield reference data."""

from __future__ import annotations

from typing import Protocol

import pandas as pd


class CashYieldDataProvider(Protocol):
    """Load reference-rate series without coupling the domain to files or HTTP."""

    def load_daily(
        self,
        *,
        path: str,
        start_date: str | None = None,
        end_date: str | None = None,
    ) -> pd.DataFrame | None: ...

    def load_monthly(
        self,
        *,
        path: str,
        start_date: str | None = None,
        end_date: str | None = None,
        fallback_rate_annual: float,
    ) -> pd.DataFrame | None: ...


def resolve_daily_rate(
    rates_frame: pd.DataFrame | None,
    date: pd.Timestamp | str,
    *,
    fallback_rate_annual: float,
) -> float:
    """Resolve the last known daily rate on or before a date."""
    fallback = (1.0 + fallback_rate_annual) ** (1.0 / 252.0) - 1.0
    if rates_frame is None or rates_frame.empty:
        return fallback
    if "date" not in rates_frame or "rate" not in rates_frame:
        return fallback

    target_date = pd.Timestamp(date)
    if target_date.tzinfo is not None:
        target_date = target_date.tz_localize(None)
    target_date = target_date.normalize()
    dates = pd.DatetimeIndex(pd.to_datetime(rates_frame["date"], errors="coerce")).normalize()
    rates = pd.to_numeric(rates_frame["rate"], errors="coerce")
    valid = ~(dates.isna() | rates.isna())
    dates = dates[valid]
    rates = rates.loc[valid].reset_index(drop=True)
    if dates.empty:
        return fallback
    if not dates.is_monotonic_increasing:
        order = dates.argsort()
        dates = dates.take(order)
        rates = rates.iloc[order].reset_index(drop=True)
    position = dates.searchsorted(target_date, side="right") - 1
    return float(rates.iloc[position]) if position >= 0 else fallback


def resolve_monthly_rate(
    rates_frame: pd.DataFrame | None,
    year: int,
    month: int,
    *,
    fallback_rate_annual: float,
) -> float:
    """Resolve one effective monthly rate with deterministic fallback behavior."""
    fallback = (1.0 + fallback_rate_annual) ** (1.0 / 12.0) - 1.0
    if rates_frame is None or rates_frame.empty:
        return fallback
    required_columns = {"year", "month", "rate"}
    if not required_columns.issubset(rates_frame.columns):
        return fallback
    matching = rates_frame[(rates_frame["year"] == year) & (rates_frame["month"] == month)]
    if not matching.empty:
        return float(matching.iloc[0]["rate"])
    rates = pd.to_numeric(rates_frame["rate"], errors="coerce").dropna()
    return float(rates.iloc[-1]) if not rates.empty else fallback

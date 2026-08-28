"""SELIC provider adapter around the compatibility data module."""

from __future__ import annotations

from typing import Any

import pandas as pd

import src.selic as legacy_selic


class LegacySelicDataProvider:
    """Load cached/official SELIC frames for domain consumers."""

    def load_daily(
        self,
        *,
        path: str,
        start_date: str | None = None,
        end_date: str | None = None,
    ) -> pd.DataFrame | None:
        return legacy_selic.get_or_create_daily_selic_data(
            path=path,
            use_download=True,
            start_date=start_date,
            end_date=end_date,
        )

    def load_monthly(
        self,
        *,
        path: str,
        start_date: str | None = None,
        end_date: str | None = None,
        fallback_rate_annual: float,
    ) -> pd.DataFrame | None:
        return legacy_selic.get_or_create_selic_data(
            path=path,
            use_download=True,
            start_date=start_date,
            end_date=end_date,
            fallback_rate_annual=fallback_rate_annual,
        )


def load_daily_selic_data(**kwargs: Any) -> pd.DataFrame | None:
    """Compatibility entrypoint for callers not yet using provider injection."""
    return legacy_selic.get_or_create_daily_selic_data(**kwargs)


def load_monthly_selic_data(**kwargs: Any) -> pd.DataFrame | None:
    """Compatibility entrypoint for callers not yet using provider injection."""
    return legacy_selic.get_or_create_selic_data(**kwargs)


def get_daily_selic_rate(*args: Any, **kwargs: Any) -> float:
    """Resolve a daily SELIC rate through the legacy compatibility implementation."""
    return float(legacy_selic.get_daily_rate(*args, **kwargs))


def get_monthly_selic_rate(*args: Any, **kwargs: Any) -> float:
    """Resolve a monthly SELIC rate through the legacy compatibility implementation."""
    return float(legacy_selic.get_monthly_rate(*args, **kwargs))

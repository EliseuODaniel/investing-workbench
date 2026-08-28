"""Market-data adapters used by application composition roots."""

from .calendars import (
    bvmf_sessions,
    calendar_name_for_asset,
    inspect_calendar_coverage,
    market_sessions,
)
from .legacy import load_market_data
from .selic import (
    LegacySelicDataProvider,
    get_daily_selic_rate,
    get_monthly_selic_rate,
    load_daily_selic_data,
    load_monthly_selic_data,
)

__all__ = [
    "LegacySelicDataProvider",
    "bvmf_sessions",
    "calendar_name_for_asset",
    "get_daily_selic_rate",
    "get_monthly_selic_rate",
    "load_daily_selic_data",
    "load_market_data",
    "load_monthly_selic_data",
    "inspect_calendar_coverage",
    "market_sessions",
]

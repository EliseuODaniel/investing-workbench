"""Compatibility adapter for the legacy market-data loader."""

from __future__ import annotations

from typing import Any

import pandas as pd

import src.data as legacy_data


def load_market_data(**kwargs: Any) -> pd.DataFrame:
    """Load market data through the legacy provider behind one infrastructure boundary."""
    return legacy_data.get_data(**kwargs)

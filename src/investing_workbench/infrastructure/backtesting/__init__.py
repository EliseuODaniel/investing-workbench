"""Backtest engine composition with infrastructure providers."""

from typing import Any

from src.investing_workbench.domain.backtest import BacktestCoreEngine
from src.investing_workbench.infrastructure.market_data import LegacySelicDataProvider


class BacktestEngine(BacktestCoreEngine):
    """Compose the domain engine with the local SELIC data adapter."""

    def __init__(self, *args: Any, **kwargs: Any) -> None:
        kwargs.setdefault("cash_yield_data_provider", LegacySelicDataProvider())
        super().__init__(*args, **kwargs)


__all__ = ["BacktestEngine"]

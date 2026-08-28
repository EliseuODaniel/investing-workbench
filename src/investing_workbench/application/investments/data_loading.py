"""Data loading helpers for investment simulations."""

from __future__ import annotations

import re
from pathlib import Path
from typing import Any, Callable

import pandas as pd

from src.investing_workbench.infrastructure.market_data import load_market_data as get_data

from .fixed_income import get_or_create_fixed_income_quotes
from .tesouro_direto import get_or_create_tesouro_direto_history


class InvestmentDataLoader:
    """Load historical series used by investment simulations."""

    def __init__(
        self,
        *,
        data_dir: str | Path,
        fixed_income_dir: str | Path,
        tesouro_direto_dir: str | Path,
        selic_path: str,
        inflation_path: str,
        get_data_func: Callable[..., pd.DataFrame] = get_data,
        get_fixed_income_quotes_func: Callable[..., pd.DataFrame] = (
            get_or_create_fixed_income_quotes
        ),
        get_tesouro_direto_history_func: Callable[..., pd.DataFrame] = (
            get_or_create_tesouro_direto_history
        ),
    ) -> None:
        self.data_dir = Path(data_dir)
        self.fixed_income_dir = Path(fixed_income_dir)
        self.tesouro_direto_dir = Path(tesouro_direto_dir)
        self.selic_path = selic_path
        self.inflation_path = inflation_path
        self._get_data = get_data_func
        self._get_fixed_income_quotes = get_fixed_income_quotes_func
        self._get_tesouro_direto_history = get_tesouro_direto_history_func
        self._tesouro_direto_history_cache: pd.DataFrame | None = None
        self._tesouro_direto_prepared_cache: dict[tuple[str, str, str], dict[str, Any]] = {}

    def clear_cache(self) -> None:
        """Clear persisted runtime caches and force next load from disk or API."""

        self._tesouro_direto_history_cache = None
        self._tesouro_direto_prepared_cache.clear()

    def load_adjusted_series(
        self,
        *,
        instrument,
        start_date: str,
        end_date: str,
        force_download: bool,
        series_cache: dict[str, pd.Series],
        strict_start: bool = True,
    ) -> pd.Series:
        cached_series = series_cache.get(instrument.instrument_id)
        if cached_series is not None:
            return cached_series.copy()

        if instrument.ticker is None:
            raise ValueError(f"{instrument.label} nao possui ticker de mercado configurado.")

        cache_path = self.data_dir / f"{instrument.instrument_id.lower()}.parquet"
        data = self._get_data(
            start=start_date,
            end=end_date,
            cache_path=str(cache_path),
            force_download=force_download,
            data_source=instrument.ticker,
            include_actions=True,
            allow_partial_start=(
                not strict_start or instrument.underlying_proxy_ticker is not None
            ),
        )
        if data.empty:
            raise ValueError(f"{instrument.label} nao retornou dados para o periodo escolhido.")

        series = self._price_series(data)
        cache_receipt = data.attrs.get("market_data_cache")
        if isinstance(cache_receipt, dict):
            series.attrs["market_data_cache"] = dict(cache_receipt)
        if instrument.underlying_proxy_ticker and self._needs_underlying_proxy(
            series,
            start_date=start_date,
            end_date=end_date,
        ):
            series = self._load_underlying_brl_proxy(
                instrument=instrument,
                listed_series=series,
                start_date=start_date,
                end_date=end_date,
                force_download=force_download,
            )
        requested_start = pd.Timestamp(start_date)
        if strict_start and series.index.min() > requested_start + pd.Timedelta(days=10):
            raise ValueError(
                f"{instrument.label} so possui historico a partir de {series.index.min().date()}."
            )

        series_cache[instrument.instrument_id] = series
        return series.copy()

    @staticmethod
    def _price_series(data: pd.DataFrame) -> pd.Series:
        adjusted = data.get("Adj Close")
        if adjusted is not None and adjusted.notna().any() and (adjusted != 0).any():
            values = adjusted
        else:
            values = data["Close"]
        series = values.dropna().astype(float)
        series.index = pd.to_datetime(series.index).tz_localize(None)
        return series.sort_index()

    @staticmethod
    def _needs_underlying_proxy(
        series: pd.Series,
        *,
        start_date: str,
        end_date: str,
    ) -> bool:
        """Detect a provider response too sparse to represent a long comparison."""
        start = pd.Timestamp(start_date).normalize()
        end = pd.Timestamp(end_date).normalize() - pd.Timedelta(days=1)
        expected_weekdays = len(pd.bdate_range(start, end))
        return expected_weekdays >= 20 and len(series) < 5

    def _load_underlying_brl_proxy(
        self,
        *,
        instrument,
        listed_series: pd.Series,
        start_date: str,
        end_date: str,
        force_download: bool,
    ) -> pd.Series:
        underlying_ticker = str(instrument.underlying_proxy_ticker)
        fx_ticker = str(instrument.underlying_proxy_fx_ticker or "USDBRL=X")
        underlying_data = self._get_data(
            start=start_date,
            end=end_date,
            cache_path=str(self.data_dir / f"{self._cache_stem(underlying_ticker)}.parquet"),
            force_download=force_download,
            data_source=underlying_ticker,
            include_actions=True,
            allow_partial_start=False,
        )
        fx_data = self._get_data(
            start=start_date,
            end=end_date,
            cache_path=str(self.data_dir / f"{self._cache_stem(fx_ticker)}.parquet"),
            force_download=force_download,
            data_source=fx_ticker,
            include_actions=False,
            allow_partial_start=False,
        )
        underlying = self._price_series(underlying_data).rename("underlying")
        fx = self._price_series(fx_data).rename("fx")
        aligned = pd.concat([underlying, fx], axis=1, join="inner").dropna()
        if aligned.empty:
            raise ValueError(
                f"{instrument.label} tem historico local insuficiente e seu proxy "
                f"{underlying_ticker} x {fx_ticker} nao retornou datas em comum."
            )

        proxy = (aligned["underlying"] * aligned["fx"]).rename(instrument.instrument_id)
        proxy.attrs["market_data_cache"] = {
            "usage": "underlying_fx_proxy",
            "data_source": instrument.ticker,
            "observed_start": proxy.index.min().date().isoformat(),
            "observed_end": proxy.index.max().date().isoformat(),
            "leading_missing_session_count": 0,
            "trailing_missing_session_count": 0,
            "listed_observation_count": len(listed_series),
            "proxy_underlying_ticker": underlying_ticker,
            "proxy_fx_ticker": fx_ticker,
            "underlying_cache": underlying_data.attrs.get("market_data_cache"),
            "fx_cache": fx_data.attrs.get("market_data_cache"),
        }
        return proxy

    @staticmethod
    def _cache_stem(ticker: str) -> str:
        return re.sub(r"[^a-z0-9]+", "_", ticker.lower()).strip("_")

    def load_fixed_income_index_series(
        self,
        *,
        instrument,
        start_date: str,
        end_date: str,
        series_cache: dict[str, pd.Series],
        strict_start: bool = True,
    ) -> pd.Series:
        cached_series = series_cache.get(instrument.instrument_id)
        if cached_series is not None:
            return cached_series.copy()

        quotes = self._get_fixed_income_quotes(
            instrument.instrument_id,
            cache_dir=self.fixed_income_dir,
            use_download=True,
            start_date=start_date,
            end_date=end_date,
        )
        series = quotes.set_index("date")["close"].astype(float).sort_index()
        cache_receipt = quotes.attrs.get("market_data_cache")
        if isinstance(cache_receipt, dict):
            series.attrs["market_data_cache"] = dict(cache_receipt)
        requested_start = pd.Timestamp(start_date)
        if strict_start and series.index.min() > requested_start + pd.Timedelta(days=5):
            raise ValueError(
                f"{instrument.label} so possui historico a partir de {series.index.min().date()}."
            )
        series_cache[instrument.instrument_id] = series
        return series.copy()

    def load_tesouro_direto_history(
        self,
        *,
        start_date: str,
        end_date: str,
        force_download: bool,
    ) -> pd.DataFrame:
        should_refresh = force_download or self._tesouro_direto_history_cache is None
        if not should_refresh and self._tesouro_direto_history_cache is not None:
            cached = self._tesouro_direto_history_cache
            cache_start = pd.Timestamp(cached["date"].min())
            cache_end = pd.Timestamp(cached["date"].max())
            should_refresh = cache_start > pd.Timestamp(start_date) or cache_end < pd.Timestamp(
                end_date
            )
        if should_refresh:
            self._tesouro_direto_history_cache = self._get_tesouro_direto_history(
                cache_dir=self.tesouro_direto_dir,
                use_download=True,
                start_date=start_date,
                end_date=end_date,
            )
            self._tesouro_direto_prepared_cache.clear()

        history = self._tesouro_direto_history_cache
        if history is None or history.empty:
            raise ValueError("Nao foi possivel carregar o historico do Tesouro Direto.")
        filtered = history[
            (history["date"] >= pd.Timestamp(start_date))
            & (history["date"] <= pd.Timestamp(end_date))
        ].copy()
        if filtered.empty:
            raise ValueError("O Tesouro Direto nao possui historico para o periodo pedido.")
        return filtered

    def prepare_tesouro_family_history(
        self,
        *,
        start_date: str,
        end_date: str,
        title_type: str,
        force_download: bool,
    ) -> dict[str, Any]:
        cache_key = (start_date, end_date, title_type)
        cached = self._tesouro_direto_prepared_cache.get(cache_key)
        if cached is not None:
            return cached

        history = self.load_tesouro_direto_history(
            start_date=start_date,
            end_date=end_date,
            force_download=force_download,
        )
        family_history = history[history["title_type"] == title_type].copy()
        if family_history.empty:
            raise ValueError(f"{title_type} nao possui historico oficial suficiente.")

        prepared = {
            "family_history": family_history,
            "grouped_quotes": {
                timestamp: frame.reset_index(drop=True)
                for timestamp, frame in family_history.groupby("date", sort=True)
            },
            "last_available_by_title": family_history.groupby("title_key")["date"].max().to_dict(),
            "candidate_cache": {},
        }
        prepared["quotes_by_title"] = {
            timestamp: {str(row["title_key"]): row for _, row in frame.iterrows()}
            for timestamp, frame in prepared["grouped_quotes"].items()
        }
        prepared["dates"] = pd.DatetimeIndex(sorted(prepared["grouped_quotes"].keys()))
        self._tesouro_direto_prepared_cache[cache_key] = prepared
        return prepared

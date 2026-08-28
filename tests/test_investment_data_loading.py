"""Focused data-quality tests for investment market series."""

from __future__ import annotations

from pathlib import Path
from typing import Any

import pandas as pd

from src.investing_workbench.application.investments.catalog import InvestmentInstrument
from src.investing_workbench.application.investments.data_loading import InvestmentDataLoader


def _frame(index: pd.DatetimeIndex, values: list[float]) -> pd.DataFrame:
    return pd.DataFrame({"Adj Close": values, "Close": values}, index=index)


def _instrument() -> InvestmentInstrument:
    return InvestmentInstrument(
        instrument_id="BQUA39",
        label="BQUA39",
        ticker="BQUA39",
        category_id="international_b3",
        category_label="Exterior via B3",
        description="BDR de ETF",
        rationale="Proxy local",
        risk_label="Media",
        region_label="Exterior via B3",
        underlying_proxy_ticker="QUAL",
        underlying_proxy_fx_ticker="USDBRL=X",
    )


def test_sparse_bdr_uses_underlying_times_fx_with_receipt(tmp_path: Path) -> None:
    index = pd.bdate_range("2021-01-04", "2021-02-26")
    calls: list[tuple[str, bool]] = []

    def fake_get_data(*, data_source: str, allow_partial_start: bool, **_: Any) -> pd.DataFrame:
        calls.append((data_source, allow_partial_start))
        if data_source == "BQUA39":
            return _frame(pd.DatetimeIndex(["2021-02-26"]), [20.0])
        if data_source == "QUAL":
            return _frame(index, [100.0 + offset for offset in range(len(index))])
        if data_source == "USDBRL=X":
            return _frame(index, [5.0] * len(index))
        raise AssertionError(data_source)

    loader = InvestmentDataLoader(
        data_dir=tmp_path,
        fixed_income_dir=tmp_path / "fixed",
        tesouro_direto_dir=tmp_path / "treasury",
        selic_path=str(tmp_path / "selic.csv"),
        inflation_path=str(tmp_path / "ipca.csv"),
        get_data_func=fake_get_data,
    )

    result = loader.load_adjusted_series(
        instrument=_instrument(),
        start_date="2021-01-01",
        end_date="2021-03-01",
        force_download=False,
        series_cache={},
    )

    assert calls == [("BQUA39", True), ("QUAL", False), ("USDBRL=X", False)]
    assert result.iloc[0] == 500.0
    assert result.iloc[-1] == (100.0 + len(index) - 1) * 5.0
    receipt = result.attrs["market_data_cache"]
    assert receipt["usage"] == "underlying_fx_proxy"
    assert receipt["listed_observation_count"] == 1


def test_sufficient_bdr_history_does_not_use_proxy(tmp_path: Path) -> None:
    index = pd.bdate_range("2021-01-04", "2021-02-26")
    calls: list[str] = []

    def fake_get_data(*, data_source: str, **_: Any) -> pd.DataFrame:
        calls.append(data_source)
        return _frame(index, [20.0 + offset for offset in range(len(index))])

    loader = InvestmentDataLoader(
        data_dir=tmp_path,
        fixed_income_dir=tmp_path / "fixed",
        tesouro_direto_dir=tmp_path / "treasury",
        selic_path=str(tmp_path / "selic.csv"),
        inflation_path=str(tmp_path / "ipca.csv"),
        get_data_func=fake_get_data,
    )

    result = loader.load_adjusted_series(
        instrument=_instrument(),
        start_date="2021-01-01",
        end_date="2021-03-01",
        force_download=False,
        series_cache={},
    )

    assert calls == ["BQUA39"]
    assert len(result) == len(index)

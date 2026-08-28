"""User-facing aggregation for market-data cache receipts."""

import pandas as pd

from src.investing_workbench.application.investments.cache_status import (
    build_market_data_cache_warnings,
)


def _series_with_receipt(receipt: dict[str, object]) -> pd.Series:
    series = pd.Series([1.0], index=[pd.Timestamp("2026-08-26")])
    series.attrs["market_data_cache"] = receipt
    return series


def test_publication_lag_warnings_are_grouped_and_grammatical() -> None:
    market_receipt = {
        "usage": "cache_hit_publication_lag",
        "observed_end": "2026-08-26",
        "trailing_missing_session_count": 1,
        "missing_unit": "session",
    }
    month_receipt = {
        "usage": "cache_hit_publication_lag",
        "observed_end": "2026-07-01",
        "trailing_missing_session_count": 2,
        "missing_unit": "month",
    }

    warnings = build_market_data_cache_warnings(
        {
            "BOVA11": _series_with_receipt(market_receipt),
            "IVVB11": _series_with_receipt(market_receipt),
            "IPCA_PROXY": _series_with_receipt(month_receipt),
        }
    )

    assert warnings == [
        (
            "BOVA11 e IVVB11 usaram dados até 26/08/2026; a fonte ainda não disponibilizou "
            "1 pregão mais recente."
        ),
        (
            "IPCA_PROXY usou dados até 07/2026; a fonte ainda não disponibilizou "
            "2 meses mais recentes."
        ),
    ]

"""Tests for selection-bias research diagnostics."""

import numpy as np
import pandas as pd

from src.investing_workbench.analytics.research_validation import (
    deflated_sharpe_probability,
    expected_maximum_sharpe,
    probability_of_backtest_overfitting,
)


def test_expected_maximum_sharpe_increases_with_search_dispersion() -> None:
    narrow = expected_maximum_sharpe([0.9, 1.0, 1.1, 1.0])
    wide = expected_maximum_sharpe([-0.5, 0.5, 1.5, 2.5])

    assert narrow > 0
    assert wide > narrow


def test_deflated_sharpe_penalizes_a_higher_selection_hurdle() -> None:
    unadjusted = deflated_sharpe_probability(
        observed_annual_sharpe=1.2,
        benchmark_annual_sharpe=0.0,
        observations=252,
        skewness=0.0,
        kurtosis=3.0,
    )
    adjusted = deflated_sharpe_probability(
        observed_annual_sharpe=1.2,
        benchmark_annual_sharpe=0.8,
        observations=252,
        skewness=0.0,
        kurtosis=3.0,
    )

    assert unadjusted is not None and adjusted is not None
    assert 0 < adjusted < unadjusted < 1


def test_cscv_pbo_is_bounded_and_reports_combinations() -> None:
    rng = np.random.default_rng(42)
    returns = pd.DataFrame(
        {
            "stable": rng.normal(0.001, 0.01, 80),
            "noisy": rng.normal(0.0, 0.02, 80),
            "weak": rng.normal(-0.0002, 0.01, 80),
        }
    )

    result = probability_of_backtest_overfitting(returns, requested_partitions=8)

    assert result["status"] == "estimated"
    assert 0 <= result["probability"] <= 1
    assert result["combination_count"] == 70


def test_cscv_pbo_refuses_an_undersized_matrix() -> None:
    result = probability_of_backtest_overfitting(pd.DataFrame({"only": [0.1] * 10}))

    assert result["status"] == "insufficient_data"
    assert result["probability"] is None

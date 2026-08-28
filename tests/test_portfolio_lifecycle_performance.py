"""Determinism checks for the vectorized lifecycle simulation."""

import pytest

from src.investing_workbench.application.investments.portfolio_lifecycle import (
    _build_stochastic_monthly_monte_carlo,
)


def test_vectorized_monte_carlo_is_deterministic_and_complete() -> None:
    kwargs = {
        "capital": 500_000.0,
        "monthly_withdrawal": 2_000.0,
        "horizon_months": 360,
        "monthly_base_return": 0.004,
        "monthly_volatility": 0.035,
        "seed_label": "SARDINHA40_B3",
    }

    first = _build_stochastic_monthly_monte_carlo(**kwargs)
    second = _build_stochastic_monthly_monte_carlo(**kwargs)

    assert first == second
    assert first["simulation_count"] == 5_000
    assert first["shock_distribution"] == "student_t"
    assert first["random_generator"] == "pcg64"
    assert first["implementation"] == "vectorized_month_steps"
    assert len(first["sample_paths"]) == 5
    assert first["success_count"] == 3_437
    assert first["success_rate"] == pytest.approx(0.6874)
    assert first["percentiles"]["final_balance_p50"] == pytest.approx(242_638.4991)
    assert first["median_exhaustion_month"] == pytest.approx(280.0)
    assert (
        first["percentiles"]["final_balance_p10"]
        <= first["percentiles"]["final_balance_p50"]
        <= first["percentiles"]["final_balance_p90"]
    )

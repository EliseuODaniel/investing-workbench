"""Promotion gates keep simulation evidence bounded."""

from src.investing_workbench.application.runs.readiness import build_research_readiness


def test_readiness_requires_temporal_liquidity_and_variable_cost_evidence() -> None:
    report = build_research_readiness(
        data_assurance={
            "requirement_met": True,
            "observed_level": "authoritative_point_in_time",
        },
        execution_cost_model="square_root",
        max_volume_participation=0.05,
        execution_calibration={
            "validation": {"beats_fixed_baseline": True},
        },
    )

    assert report["level"] == "calibrated_backtest"
    assert report["promotion_allowed"] is False
    assert report["execution_grade"] is False
    assert report["blocking_checks"] == [
        "untouched_strategy_holdout",
        "live_or_paper_reconciliation",
    ]


def test_readiness_keeps_unverified_fixed_cost_run_exploratory() -> None:
    report = build_research_readiness(
        data_assurance={"requirement_met": True, "observed_level": "unverified"},
        execution_cost_model="fixed",
        max_volume_participation=None,
        execution_calibration=None,
    )

    assert report["level"] == "exploratory"
    assert "point_in_time_data" in report["blocking_checks"]
    assert "variable_execution_costs" in report["blocking_checks"]


def test_readiness_does_not_control_raw_prices_without_corporate_actions() -> None:
    report = build_research_readiness(
        data_assurance={
            "requirement_met": True,
            "observed_level": "authoritative_point_in_time",
            "limitations": [
                "Raw prices do not provide complete economic returns without point-in-time "
                "corporate actions."
            ],
        },
        execution_cost_model="square_root",
        max_volume_participation=0.05,
        execution_calibration={"validation": {"beats_fixed_baseline": True}},
    )

    assert report["level"] == "exploratory"
    assert "complete_return_data" in report["blocking_checks"]

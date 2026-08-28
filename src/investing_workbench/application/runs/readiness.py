"""Explicit promotion gates for interpreting one backtest run."""

from __future__ import annotations

from typing import Any, Mapping


def build_research_readiness(
    *,
    data_assurance: Mapping[str, Any],
    execution_cost_model: str,
    max_volume_participation: float | None,
    execution_calibration: Mapping[str, Any] | None,
) -> dict[str, Any]:
    """Classify evidence without presenting a backtest as live validation."""
    point_in_time = bool(data_assurance.get("requirement_met")) and data_assurance.get(
        "observed_level"
    ) in {"point_in_time", "authoritative_point_in_time"}
    bounded_liquidity = max_volume_participation is not None
    variable_costs = execution_cost_model == "square_root"
    calibration_validation = (
        execution_calibration.get("validation")
        if isinstance(execution_calibration, Mapping)
        else None
    )
    calibrated_costs = bool(
        isinstance(calibration_validation, Mapping)
        and calibration_validation.get("beats_fixed_baseline")
    )
    limitations = [
        str(item).lower() for item in data_assurance.get("limitations", []) if isinstance(item, str)
    ]
    complete_return_data = not any(
        "corporate action" in item or "complete economic return" in item for item in limitations
    )

    controlled = point_in_time and complete_return_data and bounded_liquidity and variable_costs
    level = (
        "calibrated_backtest"
        if controlled and calibrated_costs
        else "controlled_backtest" if controlled else "exploratory"
    )
    checks = [
        _check(
            "causal_execution",
            True,
            "Signals and orders follow the versioned causal execution policy.",
        ),
        _check(
            "point_in_time_data",
            point_in_time,
            "Dataset temporal evidence satisfies a point-in-time requirement.",
        ),
        _check(
            "complete_return_data",
            complete_return_data,
            "Data limitations do not report missing point-in-time corporate actions.",
        ),
        _check(
            "bounded_liquidity",
            bounded_liquidity,
            "Order size is capped as a share of observed bar volume.",
        ),
        _check(
            "variable_execution_costs",
            variable_costs,
            "Execution costs react to spread, volatility, and volume participation.",
        ),
        _check(
            "observed_fill_calibration",
            calibrated_costs,
            "Cost calibration beat a fixed-cost baseline on a chronological holdout.",
        ),
        _check(
            "untouched_strategy_holdout",
            False,
            "This standalone run has no independently sealed strategy holdout receipt.",
        ),
        _check(
            "live_or_paper_reconciliation",
            False,
            "No broker or paper-trading reconciliation receipt is attached.",
        ),
    ]
    return {
        "schema_version": "iwb.research-readiness.v1",
        "level": level,
        "promotion_allowed": False,
        "execution_grade": False,
        "checks": checks,
        "blocking_checks": [item["check_id"] for item in checks if not item["passed"]],
        "next_required_actions": [
            "Validate the selected strategy on an untouched, sealed holdout period.",
            "Reconcile signals and fills against forward paper or live broker records.",
        ],
    }


def _check(check_id: str, passed: bool, evidence: str) -> dict[str, Any]:
    return {"check_id": check_id, "passed": passed, "evidence": evidence}


__all__ = ["build_research_readiness"]

"""Application service for executing persisted optimization runs."""

from __future__ import annotations

import hashlib
import json
from datetime import UTC, datetime
from typing import Any
from uuid import uuid4

import numpy as np
import pandas as pd

from src.investing_workbench.analytics import (
    deflated_sharpe_probability,
    expected_maximum_sharpe,
    probability_of_backtest_overfitting,
)
from src.investing_workbench.application.optimizations.service import OptimizationPlanningService
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.domain.optimizations import (
    OptimizationExecutionResult,
    OptimizationRequest,
    OptimizationTrialResult,
)
from src.investing_workbench.infrastructure.persistence import LocalOptimizationsRepository
from src.investing_workbench.infrastructure.provenance import build_runtime_provenance


class OptimizationExecutionService:
    """Execute planned trials and persist ranked optimization results."""

    def __init__(
        self,
        planner: OptimizationPlanningService | None = None,
        run_service: RunBacktestService | None = None,
        repository: LocalOptimizationsRepository | None = None,
    ) -> None:
        self.planner = planner or OptimizationPlanningService()
        self.run_service = run_service or RunBacktestService()
        self.repository = repository or LocalOptimizationsRepository()

    def execute(self, request: OptimizationRequest) -> OptimizationExecutionResult:
        """Execute a planned optimization and persist its manifest and results."""
        plan = self.planner.build_plan(request)
        optimization_id = self._build_optimization_id()
        trial_results: list[OptimizationTrialResult] = []

        for trial_number, trial in enumerate(plan.trials, start=1):
            started_at = datetime.now(UTC).isoformat()
            request_payload = {
                "optimization_id": optimization_id,
                "trial_id": trial.trial_id,
                "objective": request.objective,
                "direction": request.direction.value,
            }
            input_fingerprint = self._fingerprint(
                {
                    "config_path": request.config_path,
                    "strategy_name": trial.strategy_name,
                    "parameters": trial.parameters,
                    "objective": request.objective,
                    "direction": request.direction.value,
                }
            )
            try:
                response = self.run_service.run_trial(
                    config_path=request.config_path,
                    strategy_name=trial.strategy_name,
                    parameter_overrides=trial.parameters,
                    request_payload=request_payload,
                )
                strategy_result = response.results[trial.strategy_name]
                metrics_payload = strategy_result.metrics.model_dump()
                objective_value = self._extract_objective(metrics_payload, request.objective)
                run_info = response.run_info or {}
                trial_results.append(
                    OptimizationTrialResult(
                        trial_id=trial.trial_id,
                        strategy_name=trial.strategy_name,
                        parameters=trial.parameters,
                        run_id=str(run_info.get("run_id")) if run_info.get("run_id") else None,
                        objective=request.objective,
                        objective_value=objective_value,
                        metrics=metrics_payload,
                        trial_number=trial_number,
                        started_at=started_at,
                        finished_at=datetime.now(UTC).isoformat(),
                        input_fingerprint=input_fingerprint,
                    )
                )
            except Exception as exc:
                trial_results.append(
                    OptimizationTrialResult(
                        trial_id=trial.trial_id,
                        strategy_name=trial.strategy_name,
                        parameters=trial.parameters,
                        run_id=None,
                        objective=request.objective,
                        objective_value=None,
                        status="failed",
                        error=str(exc),
                        trial_number=trial_number,
                        started_at=started_at,
                        finished_at=datetime.now(UTC).isoformat(),
                        input_fingerprint=input_fingerprint,
                    )
                )

        completed = [result for result in trial_results if result.status == "completed"]
        trial_count = len(completed)
        for result in completed:
            raw_confidence = float(result.metrics.get("probabilistic_sharpe_ratio", 0.5))
            raw_pvalue = max(0.0, min(1.0, 1.0 - raw_confidence))
            result.metrics["optimization_trial_count"] = trial_count
            result.metrics["multiple_testing_adjusted_sharpe_confidence"] = 1.0 - min(
                1.0, raw_pvalue * max(trial_count, 1)
            )

        research_validation = self._build_research_validation(
            completed=completed,
            planned_trial_count=plan.trial_count,
            attempted_trial_count=len(trial_results),
        )

        warnings = list(plan.warnings)
        if trial_count > 1:
            best_adjusted_confidence = max(
                float(result.metrics.get("multiple_testing_adjusted_sharpe_confidence", 0.0))
                for result in completed
            )
            if best_adjusted_confidence < 0.95:
                warnings.append(
                    "No trial reached 95% Sharpe confidence after Bonferroni multiple-testing "
                    "adjustment; treat the ranking as exploratory."
                )
        if (
            research_validation["deflated_sharpe"]["best_probability"] is not None
            and float(research_validation["deflated_sharpe"]["best_probability"]) < 0.95
        ):
            warnings.append(
                "No trial reached 95% Deflated Sharpe probability after accounting for the "
                "full search and non-normal returns."
            )
        pbo_probability = research_validation["pbo"].get("probability")
        if pbo_probability is not None and float(pbo_probability) >= 0.5:
            warnings.append(
                "CSCV estimates at least 50% probability of backtest overfitting; the selected "
                "configuration is not robust evidence."
            )

        execution_result = OptimizationExecutionResult(
            optimization_id=optimization_id,
            created_at=datetime.now(UTC),
            config_path=request.config_path,
            objective=request.objective,
            direction=request.direction,
            mode=request.mode,
            random_seed=request.random_seed,
            strategy_names=plan.strategy_names,
            trial_count=plan.trial_count,
            truncated=plan.truncated,
            warnings=warnings,
            results=trial_results,
            plan_fingerprint=self._fingerprint(plan.to_dict()),
            research_validation=research_validation,
            provenance=build_runtime_provenance(),
        )
        self.repository.persist_execution(execution_result)
        return execution_result

    def list_optimizations(self) -> list[dict[str, object]]:
        """List persisted optimization manifests."""
        return self.repository.list_optimizations()

    def get_manifest(self, optimization_id: str) -> dict[str, object]:
        """Return a persisted optimization manifest."""
        return self.repository.get_manifest(optimization_id)

    def get_results(self, optimization_id: str) -> dict[str, object]:
        """Return persisted optimization results."""
        return self.repository.get_results(optimization_id)

    def _build_optimization_id(self) -> str:
        timestamp = datetime.now(UTC).strftime("%Y%m%dT%H%M%SZ")
        suffix = uuid4().hex[:8]
        return f"opt_{timestamp}_{suffix}"

    def _extract_objective(self, metrics_payload: dict[str, float], objective: str) -> float:
        if objective not in metrics_payload:
            raise ValueError(f"Objective '{objective}' not found in strategy metrics")
        return float(metrics_payload[objective])

    def _build_research_validation(
        self,
        *,
        completed: list[OptimizationTrialResult],
        planned_trial_count: int,
        attempted_trial_count: int,
    ) -> dict[str, Any]:
        annual_sharpes = [float(result.metrics.get("sharpe_ratio", 0.0)) for result in completed]
        benchmark = expected_maximum_sharpe(annual_sharpes)
        dsr_values: list[float] = []
        return_series: dict[str, pd.Series] = {}
        for result in completed:
            dsr = deflated_sharpe_probability(
                observed_annual_sharpe=float(result.metrics.get("sharpe_ratio", 0.0)),
                benchmark_annual_sharpe=benchmark,
                observations=int(result.metrics.get("return_observations", 0)),
                skewness=float(result.metrics.get("return_skewness", 0.0)),
                kurtosis=float(result.metrics.get("return_kurtosis", 3.0)),
            )
            result.metrics["deflated_sharpe_benchmark"] = benchmark
            result.metrics["deflated_sharpe_probability"] = dsr
            if dsr is not None:
                dsr_values.append(dsr)
            if result.run_id:
                series = self._load_trial_returns(result.run_id, result.strategy_name)
                if series is not None:
                    return_series[result.trial_id] = series

        returns = pd.DataFrame(return_series).dropna(how="any")
        pbo = probability_of_backtest_overfitting(returns)
        return {
            "trial_ledger": {
                "planned": planned_trial_count,
                "attempted": attempted_trial_count,
                "completed": len(completed),
                "failed": attempted_trial_count - len(completed),
                "complete": attempted_trial_count == planned_trial_count,
            },
            "deflated_sharpe": {
                "status": "estimated" if dsr_values else "insufficient_data",
                "selection_hurdle_annualized": benchmark,
                "best_probability": max(dsr_values) if dsr_values else None,
                "trial_count": len(annual_sharpes),
            },
            "pbo": pbo,
        }

    def _load_trial_returns(self, run_id: str, strategy_name: str) -> pd.Series | None:
        payload = self.run_service.runs_repository.get_response_payload(run_id)
        raw_results = payload.get("results", {})
        if not isinstance(raw_results, dict):
            return None
        strategy = raw_results.get(strategy_name)
        if not isinstance(strategy, dict):
            return None
        points = strategy.get("equity", [])
        if not isinstance(points, list) or len(points) < 2:
            return None
        valid_points = [point for point in points if isinstance(point, dict)]
        if len(valid_points) < 2:
            return None
        series = pd.Series(
            data=[float(point["equity"]) for point in valid_points],
            index=pd.to_datetime([point["timestamp"] for point in valid_points]),
            dtype=float,
        )
        returns = series.pct_change().replace([np.inf, -np.inf], np.nan).dropna()
        returns.name = run_id
        return returns

    @staticmethod
    def _fingerprint(payload: dict[str, object]) -> str:
        encoded = json.dumps(payload, sort_keys=True, separators=(",", ":"), default=str)
        return hashlib.sha256(encoded.encode("utf-8")).hexdigest()

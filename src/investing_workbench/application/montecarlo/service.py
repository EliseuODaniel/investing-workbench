"""Application service for Monte Carlo robustness analysis."""

from __future__ import annotations

import random
from datetime import UTC, datetime
from typing import Any
from uuid import uuid4

import numpy as np
import pandas as pd

from src.investing_workbench.application.runs import BacktestRequest, RunBacktestService
from src.investing_workbench.domain.montecarlo import (
    MonteCarloExecutionResult,
    MonteCarloMethod,
    MonteCarloRequest,
    MonteCarloSimulationSummary,
    MonteCarloStrategyResult,
)
from src.investing_workbench.infrastructure.persistence import (
    LocalMonteCarloRepository,
    LocalRunsRepository,
)


class MonteCarloSimulationService:
    """Execute Monte Carlo robustness analysis and persist its artifacts."""

    def __init__(
        self,
        run_service: RunBacktestService | None = None,
        repository: LocalMonteCarloRepository | None = None,
        runs_repository: LocalRunsRepository | None = None,
    ) -> None:
        self.run_service = run_service or RunBacktestService()
        self.repository = repository or LocalMonteCarloRepository()
        self.runs_repository = runs_repository or self.run_service.runs_repository

    def execute(self, request: MonteCarloRequest) -> MonteCarloExecutionResult:
        """Execute a Monte Carlo analysis and persist the result set."""
        config_path, source_run_id, response_payload = self._resolve_response_payload(request)
        strategy_names = request.strategy_names or list(response_payload["results"].keys())
        if not strategy_names:
            raise ValueError("No strategies available for Monte Carlo analysis")

        strategy_results: list[MonteCarloStrategyResult] = []
        warnings: list[str] = []

        for strategy_index, strategy_name in enumerate(strategy_names):
            strategy_payload = response_payload["results"].get(strategy_name)
            if strategy_payload is None:
                raise ValueError(f"Strategy '{strategy_name}' not found in source run")

            initial_capital = self._resolve_initial_capital(response_payload, strategy_payload)
            trade_returns = self._extract_trade_returns(
                strategy_payload,
                initial_capital=initial_capital,
            )
            if not trade_returns:
                warning = (
                    f"Strategy '{strategy_name}' has no closed SELL trades; Monte Carlo skipped"
                )
                warnings.append(warning)
                continue

            strategy_results.append(
                self._simulate_strategy(
                    strategy_name=strategy_name,
                    trade_returns=trade_returns,
                    initial_capital=initial_capital,
                    request=request,
                    seed_offset=strategy_index,
                )
            )

        if not strategy_results:
            raise ValueError(
                "Monte Carlo analysis requires at least one strategy with closed trades"
            )

        execution_result = MonteCarloExecutionResult(
            montecarlo_id=self._build_montecarlo_id(),
            created_at=datetime.now(UTC),
            config_path=config_path,
            source_run_id=source_run_id,
            strategy_names=[result.strategy_name for result in strategy_results],
            simulation_count=request.simulation_count,
            random_seed=request.random_seed,
            method=request.method,
            block_size=request.block_size,
            ruin_threshold_pct=request.ruin_threshold_pct,
            results=strategy_results,
            warnings=warnings,
        )
        self.repository.persist_execution(execution_result)
        return execution_result

    def list_executions(self) -> list[dict[str, object]]:
        """List persisted Monte Carlo manifests."""
        return self.repository.list_executions()

    def get_manifest(self, montecarlo_id: str) -> dict[str, object]:
        """Return a persisted Monte Carlo manifest."""
        return self.repository.get_manifest(montecarlo_id)

    def get_results(self, montecarlo_id: str) -> dict[str, object]:
        """Return persisted Monte Carlo results."""
        return self.repository.get_results(montecarlo_id)

    def _resolve_response_payload(
        self,
        request: MonteCarloRequest,
    ) -> tuple[str | None, str, dict[str, Any]]:
        if request.run_id:
            manifest = self.runs_repository.get_manifest(request.run_id)
            response_payload = self.runs_repository.get_response_payload(request.run_id)
            return str(manifest.get("config_path")), request.run_id, response_payload

        response = self.run_service.run(
            BacktestRequest(
                config_path=request.config_path,
                strategies=request.strategy_names,
            )
        )
        run_info = response.run_info or {}
        source_run_id = str(run_info.get("run_id", ""))
        if not source_run_id:
            raise ValueError("Backtest execution did not return a persisted run id")
        return request.config_path, source_run_id, response.model_dump(mode="json")

    def _extract_trade_pnls(self, strategy_payload: dict[str, Any]) -> list[float]:
        trade_pnls: list[float] = []
        for trade in strategy_payload.get("trades", []):
            if trade.get("action") != "SELL":
                continue
            pnl_value = trade.get("pnl")
            if pnl_value is None:
                continue
            trade_pnls.append(float(pnl_value))
        return trade_pnls

    def _extract_trade_returns(
        self,
        strategy_payload: dict[str, Any],
        *,
        initial_capital: float,
    ) -> list[float]:
        """Normalize each closed PnL by equity immediately before that outcome."""
        equity_points = [
            point
            for point in strategy_payload.get("equity", [])
            if isinstance(point, dict)
            and point.get("timestamp")
            and point.get("equity") is not None
        ]
        equity_points.sort(key=lambda point: pd.Timestamp(point["timestamp"]))
        equity_timestamps = pd.DatetimeIndex(
            pd.to_datetime([point["timestamp"] for point in equity_points], utc=True)
        )
        equity_values = [float(point["equity"]) for point in equity_points]
        fallback_equity = float(initial_capital)
        trade_returns: list[float] = []
        for trade in strategy_payload.get("trades", []):
            if trade.get("action") != "SELL" or trade.get("pnl") is None:
                continue
            pnl = float(trade["pnl"])
            pre_trade_equity = fallback_equity
            timestamp = trade.get("timestamp")
            if timestamp and len(equity_timestamps) > 0:
                resolved_timestamp = pd.Timestamp(timestamp)
                if resolved_timestamp.tzinfo is None:
                    resolved_timestamp = resolved_timestamp.tz_localize("UTC")
                else:
                    resolved_timestamp = resolved_timestamp.tz_convert("UTC")
                prior_index = (
                    int(equity_timestamps.searchsorted(resolved_timestamp, side="left")) - 1
                )
                if prior_index >= 0:
                    pre_trade_equity = equity_values[prior_index]
            if pre_trade_equity <= 0:
                break
            trade_returns.append(float(pnl / pre_trade_equity))
            fallback_equity += pnl
        return trade_returns

    def _resolve_initial_capital(
        self,
        response_payload: dict[str, Any],
        strategy_payload: dict[str, Any],
    ) -> float:
        buy_hold_equity = response_payload.get("buy_hold_equity", [])
        if buy_hold_equity:
            return float(buy_hold_equity[0]["equity"])

        equity_points = strategy_payload.get("equity", [])
        if equity_points:
            return float(equity_points[0]["equity"])

        raise ValueError("Unable to infer initial capital for Monte Carlo analysis")

    def _simulate_strategy(
        self,
        *,
        strategy_name: str,
        trade_returns: list[float],
        initial_capital: float,
        request: MonteCarloRequest,
        seed_offset: int,
    ) -> MonteCarloStrategyResult:
        rng = random.Random(request.random_seed + seed_offset)
        actual_stats = self._compute_path_stats(initial_capital, trade_returns)
        simulations: list[MonteCarloSimulationSummary] = []
        block_size = self._resolve_block_size(request.block_size, len(trade_returns))

        for simulation_number in range(1, request.simulation_count + 1):
            sampled_trade_returns = self._sample_trade_returns(
                trade_returns=trade_returns,
                rng=rng,
                method=request.method,
                block_size=block_size,
            )
            stats = self._compute_path_stats(initial_capital, sampled_trade_returns)
            simulations.append(
                MonteCarloSimulationSummary(
                    simulation_number=simulation_number,
                    final_equity=stats["final_equity"],
                    total_return=stats["total_return"],
                    max_drawdown=stats["max_drawdown"],
                    min_equity=stats["min_equity"],
                )
            )

        final_equities = np.array(
            [simulation.final_equity for simulation in simulations],
            dtype=float,
        )
        total_returns = np.array(
            [simulation.total_return for simulation in simulations],
            dtype=float,
        )
        max_drawdowns = np.array(
            [simulation.max_drawdown for simulation in simulations],
            dtype=float,
        )
        min_equities = np.array(
            [simulation.min_equity for simulation in simulations],
            dtype=float,
        )
        ruin_floor = initial_capital * (1 - request.ruin_threshold_pct)

        warnings = self._build_warnings(
            loss_probability=float(np.mean(final_equities < initial_capital)),
            ruin_probability=float(np.mean(min_equities <= ruin_floor)),
            worst_drawdown=float(np.min(max_drawdowns)),
        )
        if len(trade_returns) < 30:
            warnings.append(
                "Fewer than 30 closed trades are available; percentile and probability "
                "estimates are statistically fragile."
            )

        return MonteCarloStrategyResult(
            strategy_name=strategy_name,
            trade_count=len(trade_returns),
            simulation_count=request.simulation_count,
            method=request.method,
            block_size=(
                block_size if request.method == MonteCarloMethod.MOVING_BLOCK_BOOTSTRAP else None
            ),
            actual_final_equity=actual_stats["final_equity"],
            actual_total_return=actual_stats["total_return"],
            actual_max_drawdown=actual_stats["max_drawdown"],
            loss_probability=float(np.mean(final_equities < initial_capital)),
            ruin_probability=float(np.mean(min_equities <= ruin_floor)),
            percentile_05_final_equity=float(np.percentile(final_equities, 5)),
            median_final_equity=float(np.percentile(final_equities, 50)),
            percentile_95_final_equity=float(np.percentile(final_equities, 95)),
            percentile_05_total_return=float(np.percentile(total_returns, 5)),
            median_total_return=float(np.percentile(total_returns, 50)),
            percentile_95_total_return=float(np.percentile(total_returns, 95)),
            percentile_05_max_drawdown=float(np.percentile(max_drawdowns, 5)),
            median_max_drawdown=float(np.percentile(max_drawdowns, 50)),
            percentile_95_max_drawdown=float(np.percentile(max_drawdowns, 95)),
            worst_final_equity=float(np.min(final_equities)),
            best_final_equity=float(np.max(final_equities)),
            warnings=warnings,
            simulations=simulations,
        )

    def _sample_trade_pnls(
        self,
        *,
        trade_pnls: list[float],
        rng: random.Random,
        method: MonteCarloMethod,
        block_size: int,
    ) -> list[float]:
        """Compatibility wrapper; values are treated as normalized trade returns."""
        return self._sample_trade_returns(
            trade_returns=trade_pnls,
            rng=rng,
            method=method,
            block_size=block_size,
        )

    def _sample_trade_returns(
        self,
        *,
        trade_returns: list[float],
        rng: random.Random,
        method: MonteCarloMethod,
        block_size: int,
    ) -> list[float]:
        if method == MonteCarloMethod.SHUFFLE:
            sampled = trade_returns.copy()
            rng.shuffle(sampled)
            return sampled

        if method == MonteCarloMethod.MOVING_BLOCK_BOOTSTRAP:
            block_sampled: list[float] = []
            observation_count = len(trade_returns)
            while len(block_sampled) < observation_count:
                start = rng.randrange(observation_count)
                block_sampled.extend(
                    trade_returns[(start + offset) % observation_count]
                    for offset in range(block_size)
                )
            return block_sampled[:observation_count]

        return [trade_returns[rng.randrange(len(trade_returns))] for _ in trade_returns]

    def _resolve_block_size(self, requested: int | None, observation_count: int) -> int:
        """Resolve a bounded block size for serial-dependence preservation."""
        if observation_count <= 1:
            return 1
        if requested is not None:
            return min(requested, observation_count)
        return min(observation_count, max(2, int(round(observation_count**0.5))))

    def _compute_path_stats(
        self,
        initial_capital: float,
        trade_returns: list[float],
    ) -> dict[str, float]:
        equity = initial_capital
        peak = initial_capital
        min_equity = initial_capital
        max_drawdown = 0.0

        for trade_return in trade_returns:
            equity *= 1.0 + trade_return
            peak = max(peak, equity)
            min_equity = min(min_equity, equity)
            drawdown = (equity - peak) / peak if peak else 0.0
            max_drawdown = min(max_drawdown, drawdown)

        return {
            "final_equity": float(equity),
            "total_return": float((equity - initial_capital) / initial_capital),
            "max_drawdown": float(max_drawdown),
            "min_equity": float(min_equity),
        }

    def _build_warnings(
        self,
        *,
        loss_probability: float,
        ruin_probability: float,
        worst_drawdown: float,
    ) -> list[str]:
        warnings: list[str] = []
        if loss_probability >= 0.5:
            warnings.append("Loss probability is at or above 50% across simulations")
        if ruin_probability > 0:
            warnings.append("At least one simulation breached the configured ruin threshold")
        if worst_drawdown <= -0.4:
            warnings.append("Tail drawdowns reached 40% or worse in simulations")
        return warnings

    def _build_montecarlo_id(self) -> str:
        timestamp = datetime.now(UTC).strftime("%Y%m%dT%H%M%SZ")
        suffix = uuid4().hex[:8]
        return f"mc_{timestamp}_{suffix}"

"""Tests for Monte Carlo robustness analysis."""

from __future__ import annotations

import random
from pathlib import Path

import pytest

from src.investing_workbench.application.montecarlo import MonteCarloSimulationService
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.domain.montecarlo import MonteCarloMethod, MonteCarloRequest
from src.investing_workbench.infrastructure.persistence import (
    LocalMonteCarloRepository,
    LocalRunsRepository,
)


def test_montecarlo_execution_persists_results(tmp_path: Path) -> None:
    runs_repository = LocalRunsRepository(base_dir=tmp_path / "runs")
    run_service = RunBacktestService(runs_repository=runs_repository)
    repository = LocalMonteCarloRepository(base_dir=tmp_path / "montecarlo")
    service = MonteCarloSimulationService(
        run_service=run_service,
        repository=repository,
        runs_repository=runs_repository,
    )

    result = service.execute(
        MonteCarloRequest(
            config_path="configs/test.yaml",
            strategy_names=["Simple Martingale"],
            simulation_count=25,
            random_seed=7,
        )
    )

    manifest = repository.get_manifest(result.montecarlo_id)
    persisted_results = repository.get_results(result.montecarlo_id)

    assert manifest["montecarlo_id"] == result.montecarlo_id
    assert manifest["simulation_count"] == 25
    assert manifest["source_run_id"].startswith("run_")
    assert persisted_results["results"][0]["strategy_name"] == "Simple Martingale"
    assert len(persisted_results["results"][0]["simulations"]) == 25
    assert persisted_results["results"][0]["sampling_unit"] == "trade_return_on_pre_trade_equity"


def test_montecarlo_can_reuse_existing_run(tmp_path: Path) -> None:
    runs_repository = LocalRunsRepository(base_dir=tmp_path / "runs")
    run_service = RunBacktestService(runs_repository=runs_repository)
    initial_run = run_service.run_trial(
        config_path="configs/test.yaml",
        strategy_name="Simple Martingale",
        parameter_overrides={},
    )
    repository = LocalMonteCarloRepository(base_dir=tmp_path / "montecarlo")
    service = MonteCarloSimulationService(
        run_service=run_service,
        repository=repository,
        runs_repository=runs_repository,
    )

    result = service.execute(
        MonteCarloRequest(
            run_id=initial_run.run_info["run_id"],
            strategy_names=["Simple Martingale"],
            simulation_count=10,
            random_seed=13,
            method=MonteCarloMethod.SHUFFLE,
        )
    )

    assert result.source_run_id == initial_run.run_info["run_id"]
    assert result.results[0].simulation_count == 10
    assert result.results[0].method == MonteCarloMethod.SHUFFLE


def test_moving_block_bootstrap_preserves_local_trade_order() -> None:
    service = MonteCarloSimulationService()
    pnls = [1.0, 2.0, 100.0, 200.0]

    sampled = service._sample_trade_pnls(
        trade_pnls=pnls,
        rng=random.Random(7),
        method=MonteCarloMethod.MOVING_BLOCK_BOOTSTRAP,
        block_size=2,
    )

    allowed_blocks = {(1.0, 2.0), (2.0, 100.0), (100.0, 200.0), (200.0, 1.0)}
    assert tuple(sampled[:2]) in allowed_blocks
    assert tuple(sampled[2:4]) in allowed_blocks


def test_montecarlo_defaults_to_dependence_preserving_blocks() -> None:
    request = MonteCarloRequest(config_path="configs/test.yaml")

    assert request.method == MonteCarloMethod.MOVING_BLOCK_BOOTSTRAP
    assert request.block_size is None


def test_normalized_trade_paths_are_capital_scale_invariant() -> None:
    service = MonteCarloSimulationService()
    returns = [0.10, -0.05, 0.03]

    small = service._compute_path_stats(100.0, returns)
    large = service._compute_path_stats(10_000.0, returns)

    assert small["total_return"] == pytest.approx(large["total_return"])
    assert small["max_drawdown"] == pytest.approx(large["max_drawdown"])


def test_closed_pnl_is_normalized_by_equity_before_the_trade_bar() -> None:
    service = MonteCarloSimulationService()
    strategy_payload = {
        "equity": [
            {"timestamp": "2026-01-01T00:00:00Z", "equity": 1_000.0},
            {"timestamp": "2026-01-02T00:00:00Z", "equity": 1_100.0},
            {"timestamp": "2026-01-03T00:00:00Z", "equity": 900.0},
        ],
        "trades": [
            {"timestamp": "2026-01-02T00:00:00Z", "action": "SELL", "pnl": 100.0},
            {"timestamp": "2026-01-03T00:00:00Z", "action": "SELL", "pnl": -200.0},
        ],
    }

    returns = service._extract_trade_returns(strategy_payload, initial_capital=1_000.0)

    assert returns == pytest.approx([0.1, -200.0 / 1_100.0])

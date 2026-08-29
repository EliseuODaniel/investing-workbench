"""Service assembly for the CLI interface layer."""

from __future__ import annotations

from dataclasses import dataclass

from src.investing_workbench.application.allocation_workspaces import AllocationWorkspaceService
from src.investing_workbench.application.allocations import AllocationPlanningService
from src.investing_workbench.application.backtest_jobs import BacktestJobService
from src.investing_workbench.application.datasets import DatasetCatalogService
from src.investing_workbench.application.execution import ExecutionCalibrationService
from src.investing_workbench.application.experiments import ExperimentRegistryService
from src.investing_workbench.application.investments import InvestmentComparisonService
from src.investing_workbench.application.montecarlo import MonteCarloSimulationService
from src.investing_workbench.application.optimizations import (
    OptimizationExecutionService,
    OptimizationPlanningService,
)
from src.investing_workbench.application.pairs_jobs import PairsBacktestJobService
from src.investing_workbench.application.pairs_trading import PairsTradingService
from src.investing_workbench.application.research_workspaces import ResearchWorkspaceService
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.application.system import PlatformStatusService
from src.investing_workbench.application.walkforward import WalkForwardValidationService
from src.investing_workbench.bootstrap import build_platform_services


@dataclass(frozen=True)
class CliServices:
    """Runtime services used by CLI command handlers."""

    run_service: RunBacktestService
    dataset_service: DatasetCatalogService
    investment_comparison_service: InvestmentComparisonService
    experiment_registry_service: ExperimentRegistryService
    execution_calibration_service: ExecutionCalibrationService
    research_workspace_service: ResearchWorkspaceService
    optimization_planner: OptimizationPlanningService
    optimization_service: OptimizationExecutionService
    walkforward_service: WalkForwardValidationService
    montecarlo_service: MonteCarloSimulationService
    pairs_trading_service: PairsTradingService
    pairs_backtest_job_service: PairsBacktestJobService
    allocation_service: AllocationPlanningService
    allocation_workspace_service: AllocationWorkspaceService
    backtest_job_service: BacktestJobService
    system_status_service: PlatformStatusService


def build_services() -> CliServices:
    """Instantiate the service graph used by the CLI."""
    services = build_platform_services(autostart_jobs=False)
    return CliServices(
        run_service=services.run_service,
        dataset_service=services.dataset_service,
        investment_comparison_service=services.investment_comparison_service,
        experiment_registry_service=services.experiment_registry_service,
        execution_calibration_service=services.execution_calibration_service,
        research_workspace_service=services.research_workspace_service,
        optimization_planner=services.optimization_planner,
        optimization_service=services.optimization_service,
        walkforward_service=services.walkforward_service,
        montecarlo_service=services.montecarlo_service,
        pairs_trading_service=services.pairs_trading_service,
        pairs_backtest_job_service=services.pairs_backtest_job_service,
        allocation_service=services.allocation_service,
        allocation_workspace_service=services.allocation_workspace_service,
        backtest_job_service=services.backtest_job_service,
        system_status_service=services.system_status_service,
    )

"""Service assembly for the CLI interface layer."""

from __future__ import annotations

from dataclasses import dataclass

from src.investing_workbench.application.allocation_workspaces import AllocationWorkspaceService
from src.investing_workbench.application.allocations import AllocationPlanningService
from src.investing_workbench.application.backtest_jobs import (
    BacktestJobService,
    load_backtest_job_settings_from_env,
)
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
    job_settings = load_backtest_job_settings_from_env()
    run_service = RunBacktestService()
    dataset_service = DatasetCatalogService()
    pairs_trading_service = PairsTradingService(dataset_service=dataset_service)
    experiment_registry_service = ExperimentRegistryService(
        runs_repository=run_service.runs_repository,
        pairs_repository=pairs_trading_service.repository,
    )
    research_workspace_service = ResearchWorkspaceService(
        experiment_registry_service=experiment_registry_service
    )
    allocation_service = AllocationPlanningService()
    allocation_workspace_service = AllocationWorkspaceService(
        allocation_service=allocation_service,
    )
    backtest_job_service = BacktestJobService(
        run_service=run_service,
        max_workers=job_settings.max_workers,
        resume_interrupted_jobs=job_settings.resume_interrupted_jobs,
        execution_mode=job_settings.execution_mode,
        autostart=False,
    )
    pairs_backtest_job_service = PairsBacktestJobService(
        pairs_service=pairs_trading_service,
        max_workers=job_settings.max_workers,
        resume_interrupted_jobs=job_settings.resume_interrupted_jobs,
        execution_mode=job_settings.execution_mode,
        autostart=False,
    )
    return CliServices(
        run_service=run_service,
        dataset_service=dataset_service,
        investment_comparison_service=InvestmentComparisonService(),
        experiment_registry_service=experiment_registry_service,
        execution_calibration_service=ExecutionCalibrationService(),
        research_workspace_service=research_workspace_service,
        optimization_planner=OptimizationPlanningService(),
        optimization_service=OptimizationExecutionService(),
        walkforward_service=WalkForwardValidationService(),
        montecarlo_service=MonteCarloSimulationService(run_service=run_service),
        pairs_trading_service=pairs_trading_service,
        pairs_backtest_job_service=pairs_backtest_job_service,
        allocation_service=allocation_service,
        allocation_workspace_service=allocation_workspace_service,
        backtest_job_service=backtest_job_service,
        system_status_service=PlatformStatusService(
            run_service=run_service,
            dataset_service=dataset_service,
            experiment_registry_service=experiment_registry_service,
            research_workspace_service=research_workspace_service,
            allocation_workspace_service=allocation_workspace_service,
            pairs_trading_service=pairs_trading_service,
            backtest_job_service=backtest_job_service,
            pairs_backtest_job_service=pairs_backtest_job_service,
        ),
    )

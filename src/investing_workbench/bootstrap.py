"""Shared composition root for the platform's interface adapters."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Protocol

from src.investing_workbench.application.allocation_workspaces import (
    AllocationWorkspaceService,
)
from src.investing_workbench.application.allocations import AllocationPlanningService
from src.investing_workbench.application.backtest_jobs import (
    BacktestJobService,
    load_backtest_job_settings_from_env,
)
from src.investing_workbench.application.datasets import DatasetCatalogService
from src.investing_workbench.application.execution import ExecutionCalibrationService
from src.investing_workbench.application.experiments import ExperimentRegistryService
from src.investing_workbench.application.investment_workspaces import InvestmentWorkspaceService
from src.investing_workbench.application.investments import (
    InvestmentComparisonService,
    ProductDataSourceService,
)
from src.investing_workbench.application.montecarlo import MonteCarloSimulationService
from src.investing_workbench.application.optimizations import (
    OptimizationExecutionService,
    OptimizationPlanningService,
)
from src.investing_workbench.application.pairs_jobs import PairsBacktestJobService
from src.investing_workbench.application.pairs_trading import PairsTradingService
from src.investing_workbench.application.research_workspaces import ResearchWorkspaceService
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.application.scenarios import Wege3RegraAScenarioService
from src.investing_workbench.application.system import PlatformStatusService
from src.investing_workbench.application.walkforward import WalkForwardValidationService


@dataclass(frozen=True)
class PlatformServices:
    """One explicit service graph shared by the HTTP, CLI, and MCP adapters."""

    run_service: RunBacktestService
    dataset_service: DatasetCatalogService
    experiment_registry_service: ExperimentRegistryService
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
    execution_calibration_service: ExecutionCalibrationService
    wege3_regra_a_service: Wege3RegraAScenarioService
    investment_comparison_service: InvestmentComparisonService
    product_data_source_service: ProductDataSourceService
    investment_workspace_service: InvestmentWorkspaceService
    system_status_service: PlatformStatusService


class BackgroundJobServices(Protocol):
    """Structural owner of background executors that require explicit shutdown."""

    @property
    def backtest_job_service(self) -> BacktestJobService: ...

    @property
    def pairs_backtest_job_service(self) -> PairsBacktestJobService: ...


def build_platform_services(*, autostart_jobs: bool) -> PlatformServices:
    """Build the complete application service graph without interface dependencies."""
    job_settings = load_backtest_job_settings_from_env()
    run_service = RunBacktestService()
    dataset_service = DatasetCatalogService()
    pairs_trading_service = PairsTradingService(dataset_service=dataset_service)
    experiment_registry_service = ExperimentRegistryService(
        runs_repository=run_service.runs_repository,
        pairs_repository=pairs_trading_service.repository,
    )
    research_workspace_service = ResearchWorkspaceService(
        experiment_registry_service=experiment_registry_service,
    )
    optimization_planner = OptimizationPlanningService()
    optimization_service = OptimizationExecutionService(run_service=run_service)
    walkforward_service = WalkForwardValidationService()
    montecarlo_service = MonteCarloSimulationService(run_service=run_service)
    allocation_service = AllocationPlanningService()
    allocation_workspace_service = AllocationWorkspaceService(
        allocation_service=allocation_service,
    )
    execution_calibration_service = ExecutionCalibrationService()
    investment_comparison_service = InvestmentComparisonService()
    product_data_source_service = ProductDataSourceService()
    investment_workspace_service = InvestmentWorkspaceService()
    wege3_regra_a_service = Wege3RegraAScenarioService()
    backtest_job_service = BacktestJobService(
        run_service=run_service,
        max_workers=job_settings.max_workers,
        resume_interrupted_jobs=job_settings.resume_interrupted_jobs,
        execution_mode=job_settings.execution_mode,
        autostart=autostart_jobs,
    )
    pairs_backtest_job_service = PairsBacktestJobService(
        pairs_service=pairs_trading_service,
        max_workers=job_settings.max_workers,
        resume_interrupted_jobs=job_settings.resume_interrupted_jobs,
        execution_mode=job_settings.execution_mode,
        autostart=autostart_jobs,
    )
    system_status_service = PlatformStatusService(
        run_service=run_service,
        dataset_service=dataset_service,
        experiment_registry_service=experiment_registry_service,
        research_workspace_service=research_workspace_service,
        allocation_workspace_service=allocation_workspace_service,
        pairs_trading_service=pairs_trading_service,
        backtest_job_service=backtest_job_service,
        pairs_backtest_job_service=pairs_backtest_job_service,
    )
    return PlatformServices(
        run_service=run_service,
        dataset_service=dataset_service,
        experiment_registry_service=experiment_registry_service,
        research_workspace_service=research_workspace_service,
        optimization_planner=optimization_planner,
        optimization_service=optimization_service,
        walkforward_service=walkforward_service,
        montecarlo_service=montecarlo_service,
        pairs_trading_service=pairs_trading_service,
        pairs_backtest_job_service=pairs_backtest_job_service,
        allocation_service=allocation_service,
        allocation_workspace_service=allocation_workspace_service,
        backtest_job_service=backtest_job_service,
        execution_calibration_service=execution_calibration_service,
        wege3_regra_a_service=wege3_regra_a_service,
        investment_comparison_service=investment_comparison_service,
        product_data_source_service=product_data_source_service,
        investment_workspace_service=investment_workspace_service,
        system_status_service=system_status_service,
    )


def shutdown_platform_services(
    services: BackgroundJobServices,
    *,
    cancel_running: bool = False,
) -> None:
    """Release background executors owned by a composed platform service graph."""
    services.backtest_job_service.shutdown(wait=True, cancel_running=cancel_running)
    services.pairs_backtest_job_service.shutdown(wait=True, cancel_running=cancel_running)

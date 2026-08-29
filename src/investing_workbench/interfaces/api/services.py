"""Shared API service factories and request translators."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from src.api.models import MonteCarloRequestModel, OptimizationPlanRequest, WalkForwardRequestModel
from src.investing_workbench.application.allocation_workspaces import AllocationWorkspaceService
from src.investing_workbench.application.allocations import AllocationPlanningService
from src.investing_workbench.application.backtest_jobs import BacktestJobService
from src.investing_workbench.application.datasets import DatasetCatalogService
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
from src.investing_workbench.bootstrap import (
    build_platform_services,
    shutdown_platform_services,
)
from src.investing_workbench.domain.montecarlo import MonteCarloMethod, MonteCarloRequest
from src.investing_workbench.domain.optimizations import (
    OptimizationDirection,
    OptimizationMode,
    OptimizationRequest,
)
from src.investing_workbench.domain.walkforward import WalkForwardRequest


@dataclass(frozen=True)
class ApiServices:
    """Resolved service dependencies for the FastAPI interface layer."""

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
    wege3_regra_a_service: Wege3RegraAScenarioService
    investment_comparison_service: InvestmentComparisonService
    product_data_source_service: ProductDataSourceService
    investment_workspace_service: InvestmentWorkspaceService
    system_status_service: PlatformStatusService


def build_api_services(*, autostart_jobs: bool = True) -> ApiServices:
    """Build the API service graph in one explicit place."""
    services = build_platform_services(autostart_jobs=autostart_jobs)
    return ApiServices(
        run_service=services.run_service,
        dataset_service=services.dataset_service,
        experiment_registry_service=services.experiment_registry_service,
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
        wege3_regra_a_service=services.wege3_regra_a_service,
        investment_comparison_service=services.investment_comparison_service,
        product_data_source_service=services.product_data_source_service,
        investment_workspace_service=services.investment_workspace_service,
        system_status_service=services.system_status_service,
    )


def shutdown_api_services(services: ApiServices, *, cancel_running: bool = False) -> None:
    """Release in-memory worker resources owned by the API service graph."""
    shutdown_platform_services(services, cancel_running=cancel_running)


def install_service_container(app: Any, services: ApiServices) -> ApiServices:
    """Attach one API service container to the given FastAPI application state."""
    app.state.service_container = services
    app.state.get_service = lambda service_name: getattr(app.state.service_container, service_name)
    return services


def ensure_service_container(app: Any, *, autostart_jobs: bool = True) -> ApiServices:
    """Return the installed API service container, building it lazily when required."""
    container = getattr(app.state, "service_container", None)
    if container is not None:
        return container
    return install_service_container(
        app,
        build_api_services(autostart_jobs=autostart_jobs),
    )


def to_optimization_request(request: OptimizationPlanRequest) -> OptimizationRequest:
    """Convert API payloads into optimization domain requests."""
    return OptimizationRequest(
        config_path=request.config_path,
        strategy_names=request.strategies,
        parameter_space=request.parameter_space,
        strategy_parameter_spaces=request.strategy_parameter_spaces,
        mode=OptimizationMode(request.mode),
        max_trials=request.max_trials,
        random_seed=request.random_seed,
        objective=request.objective,
        direction=OptimizationDirection(request.direction),
    )


def to_walkforward_request(request: WalkForwardRequestModel) -> WalkForwardRequest:
    """Convert API payloads into walk-forward domain requests."""
    return WalkForwardRequest(
        config_path=request.config_path,
        strategy_names=request.strategies,
        train_window_days=request.train_window_days,
        test_window_days=request.test_window_days,
        step_days=request.step_days,
    )


def to_montecarlo_request(request: MonteCarloRequestModel) -> MonteCarloRequest:
    """Convert API payloads into Monte Carlo domain requests."""
    return MonteCarloRequest(
        config_path=request.config_path,
        run_id=request.run_id,
        strategy_names=request.strategies,
        simulation_count=request.simulation_count,
        random_seed=request.random_seed,
        method=MonteCarloMethod(request.method),
        block_size=request.block_size,
        ruin_threshold_pct=request.ruin_threshold_pct,
    )

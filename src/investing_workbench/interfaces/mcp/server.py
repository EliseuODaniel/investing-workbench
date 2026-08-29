"""Curated MCP server backed directly by Investing Workbench application services."""

from __future__ import annotations

import json
import logging
import shlex
from functools import wraps
from importlib.metadata import PackageNotFoundError, version
from pathlib import Path
from threading import BoundedSemaphore
from typing import Annotated, Any, Protocol

from mcp.server import MCPServer
from mcp.server.mcpserver.exceptions import ResourceError, ToolError
from mcp.types import ToolAnnotations
from pydantic import BaseModel, Field

from src.investing_workbench.application.backtest_jobs import BacktestJobService
from src.investing_workbench.application.datasets import DatasetCatalogService
from src.investing_workbench.application.investments import InvestmentComparisonService
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.application.runs.contracts import BacktestRequest
from src.investing_workbench.application.system import PlatformStatusService

from .contracts import (
    BacktestJobInput,
    BacktestJobOutput,
    CompareInvestmentsInput,
    ConfigSummary,
    DatasetDetailOutput,
    DatasetListOutput,
    Identifier,
    InstrumentSummary,
    InvestmentComparisonOutput,
    InvestmentSearchOutput,
    MarketRankingsOutput,
    RankInvestmentsInput,
    RunDetailOutput,
    RunListOutput,
    SystemStatusOutput,
)
from .presenters import (
    DISCLAIMER,
    json_value,
    present_backtest_job,
    present_comparison,
    present_dataset_detail,
    present_dataset_list,
    present_rankings,
    present_run_detail,
    present_run_list,
)

logger = logging.getLogger(__name__)

SearchText = Annotated[str | None, Field(default=None, max_length=120)]
CategoryText = Annotated[str | None, Field(default=None, max_length=80)]
SmallLimit = Annotated[int, Field(default=20, ge=1, le=50)]
RunLimit = Annotated[int, Field(default=10, ge=1, le=50)]

READ_ONLY_LOCAL = ToolAnnotations(
    readOnlyHint=True,
    destructiveHint=False,
    idempotentHint=True,
    openWorldHint=False,
)
COMPUTE_WITH_MARKET_DATA = ToolAnnotations(
    readOnlyHint=False,
    destructiveHint=False,
    idempotentHint=False,
    openWorldHint=True,
)
IDEMPOTENT_JOB_SUBMISSION = ToolAnnotations(
    readOnlyHint=False,
    destructiveHint=False,
    idempotentHint=True,
    openWorldHint=True,
)


class McpServices(Protocol):
    """Service subset required by the MCP adapter."""

    @property
    def run_service(self) -> RunBacktestService: ...

    @property
    def dataset_service(self) -> DatasetCatalogService: ...

    @property
    def investment_comparison_service(self) -> InvestmentComparisonService: ...

    @property
    def backtest_job_service(self) -> BacktestJobService: ...

    @property
    def system_status_service(self) -> PlatformStatusService: ...


class McpFacade:
    """Typed, bounded operations exposed to language-model clients."""

    def __init__(self, services: McpServices) -> None:
        self.services = services
        self._expensive_capacity = BoundedSemaphore(value=2)

    def get_system_status(self) -> SystemStatusOutput:
        """Return local readiness, artifact counts, job state, and safe backtest configs."""
        status = self.services.system_status_service.get_status()
        configs = self.services.run_service.list_configs()
        config_payloads = [_as_dict(item) for item in configs]
        return SystemStatusOutput(
            status=str(status.get("status", "unknown")),
            checked_at=_optional_string(status.get("checked_at")),
            counts={
                "configs": _safe_int(status.get("config_count"), default=len(config_payloads)),
                "datasets": _safe_int(status.get("dataset_count")),
                "due_datasets": _safe_int(status.get("due_dataset_count")),
                "artifacts": json_value(status.get("artifact_counts", {})),
                "backtest_jobs": json_value(status.get("job_counts", {})),
                "pairs_jobs": json_value(status.get("pairs_job_counts", {})),
            },
            job_runtime={
                "backtests": json_value(status.get("job_runtime", {})),
                "pairs": json_value(status.get("pairs_job_runtime", {})),
            },
            latest={
                "run_id": _optional_string(status.get("latest_run_id")),
                "backtest_job_id": _optional_string(status.get("latest_backtest_job_id")),
                "pairs_backtest_job_id": _optional_string(
                    status.get("latest_pairs_backtest_job_id")
                ),
                "pairs_backtest_id": _optional_string(status.get("latest_pairs_backtest_id")),
                "research_workspace_id": _optional_string(
                    status.get("latest_research_workspace_id")
                ),
            },
            available_configs=[ConfigSummary.model_validate(item) for item in config_payloads],
            warnings=[str(item) for item in _as_list(status.get("warnings"))],
            disclaimer=DISCLAIMER,
        )

    def search_investments(
        self,
        query: SearchText = None,
        category: CategoryText = None,
        limit: SmallLimit = 20,
        include_presets: bool = True,
    ) -> InvestmentSearchOutput:
        """Search the curated investment catalog before constructing a comparison."""
        payload = self.services.investment_comparison_service.list_catalog()
        instruments = _as_dict_list(payload.get("instruments"))
        if category:
            category_key = category.casefold()
            instruments = [
                item
                for item in instruments
                if category_key
                in {
                    str(item.get("category_id", "")).casefold(),
                    str(item.get("category_label", "")).casefold(),
                }
            ]
        if query:
            needle = query.casefold()
            instruments = [
                item
                for item in instruments
                if needle
                in " ".join(
                    str(item.get(key, ""))
                    for key in (
                        "instrument_id",
                        "ticker",
                        "label",
                        "description",
                        "category_label",
                        "risk_label",
                        "region_label",
                    )
                ).casefold()
            ]
        total = len(instruments)
        rows = instruments[:limit]
        return InvestmentSearchOutput(
            generated_at=_optional_string(payload.get("generated_at")),
            query={"text": query, "category": category, "limit": limit},
            total_matches=total,
            returned_matches=len(rows),
            instruments=[
                InstrumentSummary.model_validate(_catalog_instrument(item)) for item in rows
            ],
            presets=(
                [json_value(item) for item in _as_dict_list(payload.get("presets"))]
                if include_presets
                else []
            ),
            categories=[json_value(item) for item in _as_dict_list(payload.get("categories"))],
            sources=[json_value(item) for item in _as_dict_list(payload.get("sources"))],
            truncated=total > len(rows),
        )

    def compare_investments(
        self,
        request: CompareInvestmentsInput,
    ) -> InvestmentComparisonOutput:
        """Compare bounded alternatives with equal cash flows and return LLM-sized evidence."""
        with self._expensive_slot():
            payload = self.services.investment_comparison_service.compare(
                **request.model_dump(mode="python")
            )
        catalog = self.services.investment_comparison_service.list_catalog()
        return present_comparison(
            payload,
            data_sources=_as_dict_list(catalog.get("sources")),
            reproduction_command=_comparison_command(request),
        )

    def rank_investments(self, request: RankInvestmentsInput) -> MarketRankingsOutput:
        """Rank one bounded preset or universe; rankings are historical, not recommendations."""
        with self._expensive_slot():
            payload = self.services.investment_comparison_service.build_market_rankings_snapshot(
                **request.model_dump(mode="python")
            )
        return present_rankings(payload, reproduction_command=_ranking_command(request))

    def list_datasets(
        self,
        query: SearchText = None,
        due_only: bool = False,
        limit: SmallLimit = 20,
    ) -> DatasetListOutput:
        """List bounded local dataset metadata without reading arbitrary filesystem paths."""
        rows = self.services.dataset_service.list_datasets()
        if due_only:
            rows = [item for item in rows if bool(item.get("refresh_due", False))]
        if query:
            needle = query.casefold()
            rows = [
                item
                for item in rows
                if needle
                in " ".join(
                    str(item.get(key, "")) for key in ("dataset_id", "name", "format", "category")
                ).casefold()
            ]
        return present_dataset_list(rows, total_matches=len(rows), limit=limit)

    def inspect_dataset(self, dataset_id: Identifier) -> DatasetDetailOutput:
        """Inspect one catalogued dataset, including provenance and validation receipts."""
        payload = self.services.dataset_service.get_dataset(dataset_id)
        return present_dataset_detail(payload)

    def list_runs(self, limit: RunLimit = 10) -> RunListOutput:
        """List bounded persisted backtest runs and their MCP resource URIs."""
        rows = self.services.run_service.list_runs()
        return present_run_list(rows, total_matches=len(rows), limit=limit)

    def get_run(self, run_id: Identifier) -> RunDetailOutput:
        """Return a compact run result with metrics, quality, integrity, and warnings."""
        manifest = self.services.run_service.get_run_manifest(run_id)
        response = self.services.run_service.get_run_response(run_id)
        integrity = self.services.run_service.get_run_integrity(run_id)
        return present_run_detail(manifest, response, integrity)

    def submit_backtest(self, request: BacktestJobInput) -> BacktestJobOutput:
        """Submit an idempotent bounded backtest job using a config inside configs/."""
        config_path = _safe_config_path(request.config_path)
        backtest_request = BacktestRequest(
            config_path=config_path,
            strategies=request.strategies,
            start_date=request.start_date,
            end_date=request.end_date,
            initial_capital=request.initial_capital,
            force_download=False,
        )
        payload = self.services.backtest_job_service.create_job(
            backtest_request,
            idempotency_key=request.idempotency_key,
        )
        return present_backtest_job(payload)

    def get_backtest_job(self, job_id: Identifier) -> BacktestJobOutput:
        """Poll one asynchronous backtest job and receive the next safe action."""
        payload = self.services.backtest_job_service.get_job(job_id)
        return present_backtest_job(payload)

    def _expensive_slot(self) -> _SemaphoreSlot:
        return _SemaphoreSlot(self._expensive_capacity)


class _SemaphoreSlot:
    def __init__(self, semaphore: BoundedSemaphore) -> None:
        self._semaphore = semaphore
        self._acquired = False

    def __enter__(self) -> None:
        self._acquired = self._semaphore.acquire(timeout=0.1)
        if not self._acquired:
            raise ToolError(
                "Local comparison capacity is busy. Retry shortly or submit a backtest job."
            )

    def __exit__(self, exc_type: object, exc: object, traceback: object) -> None:
        if self._acquired:
            self._semaphore.release()


def create_mcp_server(services: McpServices) -> MCPServer:
    """Create a local-first MCP server with a curated, auditable tool surface."""
    facade = McpFacade(services)
    server = MCPServer(
        name="investing-workbench",
        title="Investing Workbench",
        description="Local investment comparison, backtesting, and research tools.",
        version=_package_version(),
        instructions=(
            "Use iwb.search_investments before comparison when identifiers are unknown. "
            "Treat every result as historical research, never as personalized financial advice. "
            "Always preserve warnings, methodology, data provenance, and the disclaimer "
            "in answers. "
            "Use asynchronous backtest jobs for long-running work and poll by explicit job id. "
            "Do not infer missing market data or suppress evidence-quality limitations."
        ),
        log_level="INFO",
    )

    _register_tool(
        server,
        facade.get_system_status,
        name="iwb.system_status",
        title="Inspect local Investing Workbench readiness",
        annotations=READ_ONLY_LOCAL,
    )
    _register_tool(
        server,
        facade.search_investments,
        name="iwb.search_investments",
        title="Search the curated investment catalog",
        annotations=READ_ONLY_LOCAL,
    )
    _register_tool(
        server,
        facade.compare_investments,
        name="iwb.compare_investments",
        title="Compare investments with equal cash flows",
        annotations=COMPUTE_WITH_MARKET_DATA,
    )
    _register_tool(
        server,
        facade.rank_investments,
        name="iwb.rank_investments",
        title="Build historical investment rankings",
        annotations=COMPUTE_WITH_MARKET_DATA,
    )
    _register_tool(
        server,
        facade.list_datasets,
        name="iwb.list_datasets",
        title="List local research datasets",
        annotations=READ_ONLY_LOCAL,
    )
    _register_tool(
        server,
        facade.inspect_dataset,
        name="iwb.inspect_dataset",
        title="Inspect dataset quality and provenance",
        annotations=READ_ONLY_LOCAL,
    )
    _register_tool(
        server,
        facade.list_runs,
        name="iwb.list_runs",
        title="List persisted backtest runs",
        annotations=READ_ONLY_LOCAL,
    )
    _register_tool(
        server,
        facade.get_run,
        name="iwb.get_run",
        title="Inspect one persisted backtest run",
        annotations=READ_ONLY_LOCAL,
    )
    _register_tool(
        server,
        facade.submit_backtest,
        name="iwb.submit_backtest",
        title="Submit an idempotent backtest job",
        annotations=IDEMPOTENT_JOB_SUBMISSION,
    )
    _register_tool(
        server,
        facade.get_backtest_job,
        name="iwb.get_backtest_job",
        title="Poll a backtest job",
        annotations=READ_ONLY_LOCAL,
    )

    @server.resource(
        "iwb://catalog/investments",
        name="investment-catalog",
        title="Complete investment catalog",
        description="Full curated catalog, presets, source registry, and methodology metadata.",
        mime_type="application/json",
    )
    def investment_catalog_resource() -> str:
        return _json_text(services.investment_comparison_service.list_catalog())

    @server.resource(
        "iwb://datasets/{dataset_id}",
        name="dataset-detail",
        title="Dataset detail",
        description=(
            "Full metadata, preview, validation, and provenance for one catalogued dataset."
        ),
        mime_type="application/json",
    )
    def dataset_resource(dataset_id: str) -> str:
        return _resource_call(lambda: services.dataset_service.get_dataset(dataset_id))

    @server.resource(
        "iwb://runs/{run_id}/manifest",
        name="run-manifest",
        title="Backtest run manifest",
        description="Persisted reproducibility manifest for one backtest run.",
        mime_type="application/json",
    )
    def run_manifest_resource(run_id: str) -> str:
        return _resource_call(lambda: services.run_service.get_run_manifest(run_id))

    @server.resource(
        "iwb://runs/{run_id}/result",
        name="run-result",
        title="Complete backtest run result",
        description="Complete result payload. Prefer iwb.get_run for a context-bounded summary.",
        mime_type="application/json",
    )
    def run_result_resource(run_id: str) -> str:
        return _resource_call(lambda: services.run_service.get_run_response(run_id))

    @server.resource(
        "iwb://backtest-jobs/{job_id}",
        name="backtest-job",
        title="Backtest job manifest",
        description="Current persisted state and event timeline for one backtest job.",
        mime_type="application/json",
    )
    def backtest_job_resource(job_id: str) -> str:
        return _resource_call(lambda: services.backtest_job_service.get_job(job_id))

    @server.resource(
        "iwb://docs/simulation-validation",
        name="simulation-validation",
        title="Simulation validation and limits",
        description="Canonical methodology, validation scope, and non-decision-grade limitations.",
        mime_type="text/markdown",
    )
    def simulation_validation_resource() -> str:
        path = _project_root() / "docs" / "SIMULATION_VALIDATION.md"
        try:
            return path.read_text(encoding="utf-8")
        except OSError as exc:
            raise ResourceError("Simulation validation documentation is unavailable.") from exc

    return server


def _register_tool(
    server: MCPServer,
    function: Any,
    *,
    name: str,
    title: str,
    annotations: ToolAnnotations,
) -> None:
    @wraps(function)
    def safe_tool(*args: Any, **kwargs: Any) -> Any:
        try:
            return function(*args, **kwargs)
        except ToolError:
            raise
        except (FileNotFoundError, KeyError, ValueError) as exc:
            raise ToolError(str(exc)) from exc

    server.tool(
        name=name,
        title=title,
        annotations=annotations,
        structured_output=True,
        meta={"iwb/schemaVersion": "investing-workbench.mcp.v1"},
    )(safe_tool)


def _resource_call(operation: Any) -> str:
    try:
        return _json_text(operation())
    except (FileNotFoundError, KeyError, ValueError) as exc:
        raise ResourceError(str(exc)) from exc


def _safe_config_path(config_path: str) -> str:
    configs_root = (Path.cwd() / "configs").resolve()
    raw_path = Path(config_path)
    candidate = (raw_path if raw_path.is_absolute() else Path.cwd() / raw_path).resolve()
    try:
        candidate.relative_to(configs_root)
    except ValueError as exc:
        raise ToolError("config_path must resolve inside the local configs/ directory") from exc
    if candidate.suffix.lower() not in {".yaml", ".yml"}:
        raise ToolError("config_path must reference a YAML file")
    if not candidate.is_file():
        raise ToolError(f"Config file does not exist inside configs/: {candidate.name}")
    return str(candidate.relative_to(Path.cwd()))


def _comparison_command(request: CompareInvestmentsInput) -> str:
    if request.custom_portfolios:
        return "iwb investments compare --request <comparison-request.json> --format json"
    parts = [
        "iwb",
        "investments",
        "compare",
        "--assets",
        *request.asset_ids,
        "--start-date",
        request.start_date,
        "--initial-capital",
        str(request.initial_capital),
        "--monthly-contribution",
        str(request.monthly_contribution),
        "--format",
        "json",
    ]
    if request.end_date:
        parts.extend(("--end-date", request.end_date))
    if request.benchmark_ids:
        parts.extend(("--benchmarks", *request.benchmark_ids))
    return shlex.join(parts)


def _ranking_command(request: RankInvestmentsInput) -> str:
    parts = [
        "iwb",
        "investments",
        "rankings",
        "--preset",
        request.preset_id,
        "--start-date",
        request.start_date,
        "--format",
        "json",
    ]
    if request.asset_ids:
        parts.extend(("--assets", *request.asset_ids))
    if request.end_date:
        parts.extend(("--end-date", request.end_date))
    return shlex.join(parts)


def _catalog_instrument(payload: dict[str, Any]) -> dict[str, Any]:
    return {
        key: json_value(payload.get(key))
        for key in (
            "instrument_id",
            "ticker",
            "label",
            "description",
            "category_id",
            "category_label",
            "risk_label",
            "region_label",
            "source_kind",
        )
    }


def _json_text(payload: Any) -> str:
    return json.dumps(json_value(payload), ensure_ascii=False, sort_keys=True)


def _as_dict(value: Any) -> dict[str, Any]:
    if isinstance(value, BaseModel):
        return value.model_dump(mode="json")
    return value if isinstance(value, dict) else {}


def _as_dict_list(value: Any) -> list[dict[str, Any]]:
    return [item for item in _as_list(value) if isinstance(item, dict)]


def _as_list(value: Any) -> list[Any]:
    return value if isinstance(value, list) else []


def _optional_string(value: Any) -> str | None:
    if value is None:
        return None
    isoformat = getattr(value, "isoformat", None)
    return str(isoformat()) if callable(isoformat) else str(value)


def _safe_int(value: object, *, default: int = 0) -> int:
    try:
        return int(str(value)) if value is not None else default
    except (TypeError, ValueError):
        return default


def _package_version() -> str:
    try:
        return version("investing-workbench")
    except PackageNotFoundError:  # pragma: no cover - editable installs include metadata
        return "0.1.0"


def _project_root() -> Path:
    return Path(__file__).resolve().parents[4]

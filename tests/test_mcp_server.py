from __future__ import annotations

import asyncio
import json
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
from mcp import Client, StdioServerParameters
from mcp.server.mcpserver.exceptions import ToolError

from src.investing_workbench.interfaces.mcp import create_mcp_server


class _SystemServiceStub:
    def get_status(self) -> dict[str, Any]:
        return {
            "status": "ok",
            "checked_at": "2026-08-28T12:00:00+00:00",
            "config_count": 1,
            "dataset_count": 2,
            "due_dataset_count": 1,
            "artifact_counts": {"runs": 1},
            "job_counts": {"queued": 0, "completed": 1},
            "job_runtime": {"execution_mode": "inline", "max_workers": 2},
            "pairs_job_counts": {},
            "pairs_job_runtime": {},
            "latest_run_id": "run_1",
            "latest_backtest_job_id": "job_1",
            "warnings": ["One dataset refresh is due."],
        }


class _InvestmentServiceStub:
    def __init__(self) -> None:
        self.compare_request: dict[str, Any] | None = None

    def list_catalog(self) -> dict[str, Any]:
        return {
            "generated_at": "2026-08-28T12:00:00+00:00",
            "categories": [
                {"category_id": "cash", "label": "Caixa"},
                {"category_id": "equities", "label": "Acoes"},
            ],
            "instruments": [
                {
                    "instrument_id": "SELIC_PROXY",
                    "ticker": None,
                    "label": "Tesouro Selic (proxy)",
                    "description": "Caixa pos-fixado",
                    "category_id": "cash",
                    "category_label": "Caixa",
                    "risk_label": "Baixo",
                    "region_label": "Brasil",
                    "source_kind": "cash_proxy",
                },
                {
                    "instrument_id": "BOVA11",
                    "ticker": "BOVA11.SA",
                    "label": "Bolsa Brasil",
                    "description": "ETF amplo",
                    "category_id": "equities",
                    "category_label": "Acoes",
                    "risk_label": "Alto",
                    "region_label": "Brasil",
                    "source_kind": "listed_security",
                },
            ],
            "presets": [{"preset_id": "first_steps", "asset_ids": ["SELIC_PROXY", "BOVA11"]}],
            "sources": [{"label": "Banco Central do Brasil", "url": "https://www.bcb.gov.br/"}],
        }

    def compare(self, **request: Any) -> dict[str, Any]:
        self.compare_request = request
        return {
            "generated_at": "2026-08-28T12:00:00+00:00",
            "request": {**request, "end_date": request.get("end_date") or "2026-08-28"},
            "results": [
                _investment_result("SELIC_PROXY", "Tesouro Selic (proxy)", 11_200.0, -0.01),
                _investment_result("BOVA11", "Bolsa Brasil", 10_800.0, -0.18),
            ],
            "benchmarks": [
                _investment_result("selic_cash", "SELIC", 11_150.0, 0.0),
            ],
            "chart": {"points": [{"date": "2026-01-01", "value": 1.0}] * 5_000},
            "real_chart": {"points": [{"date": "2026-01-01", "value": 1.0}] * 5_000},
            "assumptions": ["Same contribution schedule for every alternative."],
            "methodology_guide": {
                "title": "Como ler este estudo",
                "plain_language_summary": "Compare o mesmo fluxo de aportes.",
                "limitations": ["Historico nao garante retorno futuro."],
            },
            "study_quality": {
                "title": "Fechamento do estudo",
                "readiness_score": 1.0,
                "readiness_label": "Completo",
                "checks": [{"status": "complete"}],
            },
            "warnings": ["Proxy historico utilizado."],
        }

    def build_market_rankings_snapshot(self, **request: Any) -> dict[str, Any]:
        return {
            "generated_at": "2026-08-28T12:00:00+00:00",
            "request": request,
            "market_rankings": {
                "title": "Rankings de mercado",
                "universe_label": "2 alternativas selecionadas",
                "as_of_date": "2026-08-28",
                "rankings": [
                    {
                        "ranking_id": "real_return",
                        "label": "Retorno real",
                        "metric_label": "CAGR real",
                        "methodology": "Ordena pelo retorno real anualizado.",
                        "rows": [
                            {
                                "rank": index,
                                "instrument_id": f"ASSET_{index}",
                                "label": f"Asset {index}",
                                "value": 0.1 / index,
                            }
                            for index in range(1, 9)
                        ],
                    }
                ],
            },
            "market_screeners": {
                "presets": [
                    {
                        "preset_id": "positive_real_return",
                        "label": "Retorno real positivo",
                        "rows": [{"instrument_id": "SELIC_PROXY", "label": "SELIC"}],
                    }
                ]
            },
            "warnings": [],
        }


class _DatasetServiceStub:
    def list_datasets(self) -> list[dict[str, object]]:
        return [
            {
                "dataset_id": "bova11_parquet",
                "name": "bova11",
                "format": "parquet",
                "category": "market",
                "row_count": 100,
                "refresh_due": False,
                "data_fingerprint": "abc",
            },
            {
                "dataset_id": "selic_csv",
                "name": "selic",
                "format": "csv",
                "category": "rates",
                "row_count": 200,
                "refresh_due": True,
                "data_fingerprint": "def",
            },
        ]

    def get_dataset(self, dataset_id: str) -> dict[str, object]:
        if dataset_id != "selic_csv":
            raise FileNotFoundError(f"Dataset not found: {dataset_id}")
        return {
            "dataset_id": dataset_id,
            "name": "selic",
            "row_count": 200,
            "preview_rows": [{"date": "2026-01-01", "value": 0.1}] * 8,
            "validation": {"status": "valid"},
            "validation_warnings": [],
            "provenance": {"source": "BCB"},
        }


class _RunServiceStub:
    def list_configs(self) -> list[dict[str, Any]]:
        return [
            {
                "name": "test",
                "path": "configs/test.yaml",
                "display_name": "Test",
                "strategies": ["Buy & Hold"],
            }
        ]

    def list_runs(self) -> list[dict[str, object]]:
        return [self.get_run_manifest("run_1")]

    def get_run_manifest(self, run_id: str) -> dict[str, object]:
        if run_id != "run_1":
            raise FileNotFoundError(f"Run not found: {run_id}")
        return {
            "run_id": run_id,
            "created_at": "2026-08-28T12:00:00+00:00",
            "config_path": "configs/test.yaml",
            "strategy_names": ["Buy & Hold"],
            "benchmark_names": ["SELIC"],
            "data_fingerprint": "abc",
        }

    def get_run_response(self, run_id: str) -> dict[str, object]:
        self.get_run_manifest(run_id)
        return {
            "results": {
                "Buy & Hold": {
                    "strategy_name": "Buy & Hold",
                    "metrics": {"total_return": 0.12, "max_drawdown": -0.08},
                    "trades": [{"action": "BUY"}] * 20,
                    "equity": [{"timestamp": "2026-01-01", "equity": 100.0}] * 5_000,
                    "warnings": [],
                }
            },
            "data_info": {"rows": 100},
            "run_info": {"run_id": run_id, "methodology_version": "causal-execution-v2"},
            "run_quality": {"status": "controlled"},
            "warnings": ["Historical research only."],
        }

    def get_run_integrity(self, run_id: str) -> dict[str, object]:
        self.get_run_manifest(run_id)
        return {"status": "valid", "run_id": run_id}


class _JobServiceStub:
    def __init__(self) -> None:
        self.submitted_request: dict[str, Any] | None = None
        self.idempotency_key: str | None = None

    def create_job(self, request: Any, *, idempotency_key: str | None) -> dict[str, Any]:
        self.submitted_request = request.model_dump()
        self.idempotency_key = idempotency_key
        return self.get_job("job_1")

    def get_job(self, job_id: str) -> dict[str, Any]:
        if job_id != "job_1":
            raise FileNotFoundError(f"Job not found: {job_id}")
        return {
            "job_id": job_id,
            "status": "queued",
            "created_at": "2026-08-28T12:00:00+00:00",
            "updated_at": "2026-08-28T12:00:00+00:00",
            "progress": {"phase": "queued", "percent": 0.0},
            "attempt_count": 1,
            "run_id": None,
            "result_available": False,
            "error": None,
        }


def _services() -> SimpleNamespace:
    return SimpleNamespace(
        system_status_service=_SystemServiceStub(),
        investment_comparison_service=_InvestmentServiceStub(),
        dataset_service=_DatasetServiceStub(),
        run_service=_RunServiceStub(),
        backtest_job_service=_JobServiceStub(),
    )


def _investment_result(
    instrument_id: str,
    label: str,
    final_value: float,
    max_drawdown: float,
) -> dict[str, Any]:
    return {
        "instrument_id": instrument_id,
        "label": label,
        "category_label": "Teste",
        "risk_label": "Medio",
        "source_kind": "test",
        "invested_total": 10_000.0,
        "final_value": final_value,
        "final_value_net": final_value - 10.0,
        "final_value_real": final_value - 100.0,
        "final_value_real_net": final_value - 110.0,
        "total_return_on_invested": final_value / 10_000.0 - 1.0,
        "cagr": 0.1,
        "real_cagr": 0.06,
        "real_cagr_net": 0.05,
        "annual_volatility": 0.12,
        "max_drawdown": max_drawdown,
        "availability_start": "2025-01-01",
        "availability_end": "2026-08-28",
    }


def _call(server: Any, name: str, arguments: dict[str, Any]) -> Any:
    return asyncio.run(server.call_tool(name, arguments))


def test_mcp_exposes_curated_typed_tool_surface_and_resources() -> None:
    server = create_mcp_server(_services())

    tools = asyncio.run(server.list_tools())
    resources = asyncio.run(server.list_resources())
    templates = asyncio.run(server.list_resource_templates())

    assert [tool.name for tool in tools] == [
        "iwb.system_status",
        "iwb.search_investments",
        "iwb.compare_investments",
        "iwb.rank_investments",
        "iwb.list_datasets",
        "iwb.inspect_dataset",
        "iwb.list_runs",
        "iwb.get_run",
        "iwb.submit_backtest",
        "iwb.get_backtest_job",
    ]
    assert all(tool.output_schema is not None for tool in tools)
    assert tools[0].annotations is not None
    assert tools[0].annotations.read_only_hint is True
    assert tools[2].annotations is not None
    assert tools[2].annotations.open_world_hint is True
    assert tools[8].annotations is not None
    assert tools[8].annotations.idempotent_hint is True
    assert {str(resource.uri) for resource in resources} == {
        "iwb://catalog/investments",
        "iwb://docs/simulation-validation",
    }
    assert len(templates) == 4


def test_mcp_status_and_catalog_search_are_structured_and_bounded() -> None:
    server = create_mcp_server(_services())

    status = _call(server, "iwb.system_status", {})
    search = _call(server, "iwb.search_investments", {"query": "bolsa", "limit": 1})

    assert status.is_error is False
    assert status.structured_content["counts"]["datasets"] == 2
    assert status.structured_content["available_configs"][0]["path"] == "configs/test.yaml"
    assert search.is_error is False
    assert search.structured_content["total_matches"] == 1
    assert search.structured_content["instruments"][0]["instrument_id"] == "BOVA11"


def test_mcp_comparison_omits_large_series_but_preserves_evidence() -> None:
    services = _services()
    server = create_mcp_server(services)

    result = _call(
        server,
        "iwb.compare_investments",
        {
            "request": {
                "asset_ids": ["SELIC_PROXY", "BOVA11"],
                "start_date": "2025-01-01",
                "end_date": "2026-08-28",
                "monthly_contribution": 500.0,
            }
        },
    )

    payload = result.structured_content
    serialized = json.dumps(payload)
    assert result.is_error is False
    assert len(payload["results"]) == 2
    assert payload["leaders"]["highest_final_value"]["instrument_id"] == "SELIC_PROXY"
    assert payload["warning_count"] == 1
    assert payload["data_sources"][0]["label"] == "Banco Central do Brasil"
    assert "chart.points" in payload["omitted_sections"]
    assert "2026-01-01" not in serialized
    assert len(serialized.encode("utf-8")) < 20_000
    assert services.investment_comparison_service.compare_request is not None


def test_mcp_rankings_limit_each_ranking_to_five_rows() -> None:
    server = create_mcp_server(_services())

    result = _call(server, "iwb.rank_investments", {"request": {"preset_id": "first_steps"}})

    assert result.is_error is False
    assert len(result.structured_content["rankings"][0]["rows"]) == 5
    assert result.structured_content["screeners"][0]["preset_id"] == "positive_real_return"


def test_mcp_dataset_and_run_tools_return_compact_receipts() -> None:
    server = create_mcp_server(_services())

    datasets = _call(server, "iwb.list_datasets", {"due_only": True})
    detail = _call(server, "iwb.inspect_dataset", {"dataset_id": "selic_csv"})
    runs = _call(server, "iwb.list_runs", {"limit": 1})
    run = _call(server, "iwb.get_run", {"run_id": "run_1"})

    assert datasets.structured_content["datasets"][0]["dataset_id"] == "selic_csv"
    assert len(detail.structured_content["preview_rows"]) == 5
    assert runs.structured_content["runs"][0]["result_resource_uri"].endswith("/result")
    assert run.structured_content["strategies"][0]["trade_count"] == 20
    assert "equity" not in json.dumps(run.structured_content)
    assert run.structured_content["integrity"]["status"] == "valid"


def test_mcp_submit_backtest_is_path_bounded_and_idempotent() -> None:
    services = _services()
    server = create_mcp_server(services)

    with pytest.raises(ToolError, match="inside the local configs"):
        _call(
            server,
            "iwb.submit_backtest",
            {
                "request": {
                    "config_path": "../outside.yaml",
                    "idempotency_key": "test-invalid-path",
                }
            },
        )

    result = _call(
        server,
        "iwb.submit_backtest",
        {
            "request": {
                "config_path": "configs/test.yaml",
                "strategies": ["Buy & Hold"],
                "idempotency_key": "test-job-0001",
            }
        },
    )

    assert result.structured_content["job_id"] == "job_1"
    assert result.structured_content["next_action"].startswith("Poll iwb.get_backtest_job")
    assert services.backtest_job_service.idempotency_key == "test-job-0001"
    assert services.backtest_job_service.submitted_request["force_download"] is False


def test_mcp_rejects_oversized_inputs_and_surfaces_expected_errors() -> None:
    server = create_mcp_server(_services())

    with pytest.raises(ToolError, match="at most 12 items"):
        _call(
            server,
            "iwb.compare_investments",
            {"request": {"asset_ids": [f"ASSET_{index}" for index in range(13)]}},
        )

    with pytest.raises(ToolError, match="Dataset not found"):
        _call(server, "iwb.inspect_dataset", {"dataset_id": "missing_dataset"})

    with pytest.raises(ToolError, match="String should match pattern"):
        _call(server, "iwb.get_run", {"run_id": "../outside"})


def test_mcp_stdio_entrypoint_negotiates_and_serves_a_tool() -> None:
    async def exercise_stdio() -> None:
        parameters = StdioServerParameters(
            command="uv",
            args=["run", "iwb-mcp"],
            cwd=Path.cwd(),
        )
        async with Client(parameters, read_timeout_seconds=20) as client:
            listed = await client.list_tools()
            result = await client.call_tool(
                "iwb.search_investments",
                {"query": "SELIC", "limit": 2},
            )
            resource = await client.read_resource("iwb://docs/simulation-validation")

            assert len(listed.tools) == 10
            assert result.is_error is False
            assert result.structured_content["returned_matches"] >= 1
            assert "Validation" in resource.contents[0].text

    asyncio.run(exercise_stdio())

"""Bounded MCP presenters that keep large research payloads out of model context."""

from __future__ import annotations

from datetime import date, datetime
from typing import Any

from pydantic import BaseModel

from .contracts import (
    BacktestJobOutput,
    DatasetDetailOutput,
    DatasetListOutput,
    DatasetSummaryOutput,
    InvestmentComparisonOutput,
    InvestmentResultSummary,
    MarketRankingsOutput,
    MarketRankingSummary,
    RunDetailOutput,
    RunListItem,
    RunListOutput,
    StrategyResultSummary,
)

DISCLAIMER = (
    "Estudo historico e didatico. Nao constitui recomendacao de investimento nem garante "
    "resultados futuros. Considere premissas, impostos, custos, liquidez e avisos do estudo."
)
MAX_WARNINGS = 30


def present_comparison(
    payload: dict[str, Any],
    *,
    data_sources: list[dict[str, Any]],
    reproduction_command: str,
) -> InvestmentComparisonOutput:
    results = [
        _investment_result(row, rank=index)
        for index, row in enumerate(_dict_list(payload.get("results")), start=1)
    ]
    benchmarks = [
        _investment_result(row, rank=index)
        for index, row in enumerate(_dict_list(payload.get("benchmarks")), start=1)
    ]
    warnings = [str(item) for item in _list(payload.get("warnings"))]
    methodology = _select(
        _dict(payload.get("methodology_guide")),
        "title",
        "plain_language_summary",
        "comparison_rule",
        "inflation_rule",
        "limitations",
    )
    assumptions = _list(payload.get("assumptions"))[:20]
    return InvestmentComparisonOutput(
        generated_at=_string(payload.get("generated_at")),
        request=_json_dict(payload.get("request")),
        results=results,
        benchmarks=benchmarks,
        leaders={
            "highest_final_value": _leader(results, "final_value", reverse=True),
            "highest_real_cagr": _leader(results, "real_cagr", reverse=True),
            "lowest_drawdown": _leader(results, "max_drawdown", reverse=True),
            "lowest_volatility": _leader(results, "annual_volatility", reverse=False),
        },
        study_quality=_select(
            _dict(payload.get("study_quality")),
            "title",
            "readiness_score",
            "readiness_label",
            "summary",
            "checks",
        ),
        methodology=methodology,
        assumptions=[_json_value(item) for item in assumptions],
        data_sources=[_json_dict(item) for item in data_sources],
        warnings=warnings[:MAX_WARNINGS],
        warning_count=len(warnings),
        warnings_truncated=len(warnings) > MAX_WARNINGS,
        omitted_sections=[
            "chart.points",
            "real_chart.points",
            "full fixed-income windows",
            "full retirement Monte Carlo trajectories",
            "component time series",
        ],
        reproduction_command=reproduction_command,
        disclaimer=DISCLAIMER,
    )


def present_rankings(
    payload: dict[str, Any],
    *,
    reproduction_command: str,
) -> MarketRankingsOutput:
    market_rankings = _dict(payload.get("market_rankings"))
    market_screeners = _dict(payload.get("market_screeners"))
    warnings = [str(item) for item in _list(payload.get("warnings"))]
    rankings = []
    for item in _dict_list(market_rankings.get("rankings")):
        rankings.append(
            MarketRankingSummary(
                ranking_id=str(item.get("ranking_id", "unknown")),
                label=str(item.get("label", item.get("ranking_id", "Ranking"))),
                metric_label=_optional_string(item.get("metric_label")),
                methodology=_optional_string(item.get("methodology")),
                rows=[_compact_ranking_row(row) for row in _dict_list(item.get("rows"))[:5]],
            )
        )
    screeners = []
    for item in _dict_list(market_screeners.get("presets")):
        screeners.append(
            {
                **_select(item, "preset_id", "label", "description", "methodology"),
                "rows": [_compact_ranking_row(row) for row in _dict_list(item.get("rows"))[:5]],
            }
        )
    return MarketRankingsOutput(
        generated_at=_string(payload.get("generated_at")),
        request=_json_dict(payload.get("request")),
        title=str(market_rankings.get("title", "Rankings de mercado")),
        universe_label=_optional_string(market_rankings.get("universe_label")),
        as_of_date=_optional_string(market_rankings.get("as_of_date")),
        rankings=rankings,
        screeners=screeners,
        warnings=warnings[:MAX_WARNINGS],
        warning_count=len(warnings),
        reproduction_command=reproduction_command,
        disclaimer=DISCLAIMER,
    )


def present_dataset_list(
    datasets: list[dict[str, object]],
    *,
    total_matches: int,
    limit: int,
) -> DatasetListOutput:
    rows = datasets[:limit]
    return DatasetListOutput(
        total_matches=total_matches,
        returned_matches=len(rows),
        datasets=[_dataset_summary(item) for item in rows],
        truncated=total_matches > len(rows),
    )


def present_dataset_detail(payload: dict[str, object]) -> DatasetDetailOutput:
    dataset_id = str(payload.get("dataset_id", "unknown"))
    preview = _dict_list(payload.get("preview_rows"))[:5]
    compact = {
        key: _json_value(value)
        for key, value in payload.items()
        if key not in {"preview_rows", "validation", "validation_warnings", "provenance"}
    }
    return DatasetDetailOutput(
        dataset=compact,
        preview_rows=[_json_dict(item) for item in preview],
        validation=_json_dict(payload.get("validation")),
        validation_warnings=[str(item) for item in _list(payload.get("validation_warnings"))],
        provenance=_json_dict(payload.get("provenance")),
        resource_uri=f"iwb://datasets/{dataset_id}",
    )


def present_run_list(
    runs: list[dict[str, object]],
    *,
    total_matches: int,
    limit: int,
) -> RunListOutput:
    rows = runs[:limit]
    return RunListOutput(
        total_matches=total_matches,
        returned_matches=len(rows),
        runs=[_run_manifest(item) for item in rows],
        truncated=total_matches > len(rows),
    )


def present_run_detail(
    manifest: dict[str, object],
    response: dict[str, object],
    integrity: dict[str, object],
) -> RunDetailOutput:
    strategies = []
    raw_results = _dict(response.get("results"))
    for name, value in raw_results.items():
        result = _dict(value)
        trades = _list(result.get("trades"))
        warnings = _list(result.get("warnings"))
        strategies.append(
            StrategyResultSummary(
                strategy_name=str(result.get("strategy_name", name)),
                metrics=_json_dict(result.get("metrics")),
                trade_count=len(trades),
                warning_count=len(warnings),
            )
        )
    warnings = [str(item) for item in _list(response.get("warnings"))]
    run_item = _run_manifest(manifest)
    return RunDetailOutput(
        manifest=run_item,
        strategies=strategies,
        data_info=_json_dict(response.get("data_info")),
        run_info=_compact_run_info(_dict(response.get("run_info"))),
        run_quality=(
            _json_dict(response.get("run_quality")) if response.get("run_quality") else None
        ),
        warnings=warnings[:MAX_WARNINGS],
        warning_count=len(warnings),
        integrity=_json_dict(integrity),
        manifest_resource_uri=run_item.manifest_resource_uri,
        result_resource_uri=run_item.result_resource_uri,
        disclaimer=DISCLAIMER,
    )


def present_backtest_job(payload: dict[str, Any]) -> BacktestJobOutput:
    job_id = str(payload.get("job_id", "unknown"))
    run_id = _optional_string(payload.get("run_id"))
    status = str(payload.get("status", "unknown"))
    if status == "completed" and run_id:
        next_action = f"Call iwb.get_run with run_id={run_id}."
    elif status in {"failed", "cancelled"}:
        next_action = "Inspect error and use the CLI to adjust or resume the job if appropriate."
    else:
        next_action = f"Poll iwb.get_backtest_job with job_id={job_id}."
    return BacktestJobOutput(
        job_id=job_id,
        status=status,
        created_at=_optional_string(payload.get("created_at")),
        updated_at=_optional_string(payload.get("updated_at")),
        progress=_json_dict(payload.get("progress")),
        attempt_count=int(payload.get("attempt_count", 1)),
        run_id=run_id,
        result_available=bool(payload.get("result_available", False)),
        error=_optional_string(payload.get("error")),
        job_resource_uri=f"iwb://backtest-jobs/{job_id}",
        result_resource_uri=(f"iwb://runs/{run_id}/result" if run_id else None),
        next_action=next_action,
    )


def json_value(value: Any) -> Any:
    """Public JSON normalizer used by MCP resources."""
    return _json_value(value)


def _investment_result(row: dict[str, Any], *, rank: int) -> InvestmentResultSummary:
    return InvestmentResultSummary(
        rank=rank,
        instrument_id=str(row.get("instrument_id", row.get("benchmark_id", "unknown"))),
        label=str(row.get("label", row.get("instrument_id", "Unknown"))),
        category_label=_optional_string(row.get("category_label")),
        risk_label=_optional_string(row.get("risk_label")),
        source_kind=_optional_string(row.get("source_kind")),
        invested_total=_float(row.get("invested_total")),
        final_value=_float(row.get("final_value")),
        final_value_net=_float(row.get("final_value_net", row.get("final_value"))),
        final_value_real=_float(row.get("final_value_real", row.get("final_value"))),
        final_value_real_net=_float(
            row.get("final_value_real_net", row.get("final_value_real", row.get("final_value")))
        ),
        total_return_on_invested=_float(row.get("total_return_on_invested")),
        cagr=_float(row.get("cagr")),
        real_cagr=_float(row.get("real_cagr", row.get("cagr"))),
        real_cagr_net=_float(row.get("real_cagr_net", row.get("real_cagr", row.get("cagr")))),
        annual_volatility=_float(row.get("annual_volatility")),
        max_drawdown=_float(row.get("max_drawdown")),
        availability_start=_optional_string(row.get("availability_start")),
        availability_end=_optional_string(row.get("availability_end")),
    )


def _leader(
    results: list[InvestmentResultSummary],
    field: str,
    *,
    reverse: bool,
) -> dict[str, Any] | None:
    if not results:
        return None
    row = sorted(results, key=lambda item: float(getattr(item, field)), reverse=reverse)[0]
    return {
        "instrument_id": row.instrument_id,
        "label": row.label,
        "metric": field,
        "value": getattr(row, field),
    }


def _dataset_summary(payload: dict[str, object]) -> DatasetSummaryOutput:
    dataset_id = str(payload.get("dataset_id", "unknown"))
    return DatasetSummaryOutput(
        dataset_id=dataset_id,
        name=str(payload.get("name", dataset_id)),
        format=_optional_string(payload.get("format")),
        category=_optional_string(payload.get("category")),
        row_count=_optional_int(payload.get("row_count")),
        start_timestamp=_optional_string(payload.get("start_timestamp")),
        end_timestamp=_optional_string(payload.get("end_timestamp")),
        last_modified=_optional_string(payload.get("last_modified")),
        refresh_due=bool(payload.get("refresh_due", False)),
        data_fingerprint=_optional_string(payload.get("data_fingerprint")),
        resource_uri=f"iwb://datasets/{dataset_id}",
    )


def _run_manifest(payload: dict[str, object]) -> RunListItem:
    run_id = str(payload.get("run_id", "unknown"))
    return RunListItem(
        run_id=run_id,
        created_at=_optional_string(payload.get("created_at")),
        config_path=_optional_string(payload.get("config_path")),
        strategy_names=[str(item) for item in _list(payload.get("strategy_names"))],
        benchmark_names=[str(item) for item in _list(payload.get("benchmark_names"))],
        data_fingerprint=_optional_string(payload.get("data_fingerprint")),
        run_quality=(
            _json_dict(payload.get("run_quality")) if payload.get("run_quality") else None
        ),
        manifest_resource_uri=f"iwb://runs/{run_id}/manifest",
        result_resource_uri=f"iwb://runs/{run_id}/result",
    )


def _compact_ranking_row(row: dict[str, Any]) -> dict[str, Any]:
    return _select(
        row,
        "rank",
        "instrument_id",
        "label",
        "value",
        "display_value",
        "secondary_value",
        "metric_label",
        "interpretation",
    )


def _compact_run_info(payload: dict[str, Any]) -> dict[str, Any]:
    return _select(
        payload,
        "run_id",
        "methodology_version",
        "execution_policy",
        "execution_cost_model",
        "data_fingerprint",
        "config_fingerprint",
        "data_assurance",
        "research_readiness",
        "provenance",
    )


def _select(payload: dict[str, Any], *keys: str) -> dict[str, Any]:
    return {key: _json_value(payload[key]) for key in keys if payload.get(key) is not None}


def _dict(value: Any) -> dict[str, Any]:
    return value if isinstance(value, dict) else {}


def _dict_list(value: Any) -> list[dict[str, Any]]:
    return [item for item in _list(value) if isinstance(item, dict)]


def _list(value: Any) -> list[Any]:
    return value if isinstance(value, list) else []


def _json_dict(value: Any) -> dict[str, Any]:
    normalized = _json_value(value)
    return normalized if isinstance(normalized, dict) else {}


def _json_value(value: Any) -> Any:
    if isinstance(value, BaseModel):
        return _json_value(value.model_dump(mode="json"))
    if isinstance(value, dict):
        return {str(key): _json_value(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [_json_value(item) for item in value]
    if isinstance(value, (date, datetime)):
        return value.isoformat()
    if value is None or isinstance(value, (str, int, float, bool)):
        return value
    item_method = getattr(value, "item", None)
    if callable(item_method):
        try:
            return _json_value(item_method())
        except (TypeError, ValueError):
            pass
    return str(value)


def _string(value: Any) -> str | None:
    return _optional_string(value)


def _optional_string(value: Any) -> str | None:
    if value is None:
        return None
    if isinstance(value, (date, datetime)):
        return value.isoformat()
    return str(value)


def _float(value: Any) -> float:
    try:
        return float(value or 0.0)
    except (TypeError, ValueError):
        return 0.0


def _optional_int(value: Any) -> int | None:
    if value is None:
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None

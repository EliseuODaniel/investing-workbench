"""CLI adapter for the flagship investment-comparison workflow."""

from __future__ import annotations

import argparse
import json
import sys
from datetime import date, datetime
from pathlib import Path
from typing import Any

import yaml

from src.investing_workbench.interfaces.cli.contracts import InvestmentCompareInput
from src.investing_workbench.interfaces.cli.services import CliServices

COMMANDS = {"investments-catalog", "investments-compare", "investments-rankings"}


def handle(args: argparse.Namespace, services: CliServices) -> None:
    """Dispatch investment catalog, comparison, and ranking commands."""
    try:
        if args.command == "investments-catalog":
            _handle_catalog(args, services)
        elif args.command == "investments-compare":
            _handle_compare(args, services)
        elif args.command == "investments-rankings":
            _handle_rankings(args, services)
    except Exception as exc:
        print(f"Investment command failed: {exc}", file=sys.stderr)
        raise SystemExit(1) from exc


def _handle_catalog(args: argparse.Namespace, services: CliServices) -> None:
    payload = services.investment_comparison_service.list_catalog()
    filtered = _filter_catalog(payload, category=args.category, search=args.search)
    content = _json_text(filtered) if args.format == "json" else _catalog_text(filtered)
    _emit(content, output=args.output)


def _handle_compare(args: argparse.Namespace, services: CliServices) -> None:
    if args.request:
        raw_payload = _read_structured_payload(args.request)
    else:
        catalog = services.investment_comparison_service.list_catalog()
        raw_payload = _direct_compare_payload(args, catalog)

    request = InvestmentCompareInput.model_validate(raw_payload)
    payload = services.investment_comparison_service.compare(**request.model_dump())
    if args.output:
        _emit(_json_text(payload), output=args.output)
    elif args.format == "json":
        print(_json_text(payload))
    else:
        print(_comparison_summary(payload))


def _handle_rankings(args: argparse.Namespace, services: CliServices) -> None:
    payload = services.investment_comparison_service.build_market_rankings_snapshot(
        preset_id=args.preset,
        asset_ids=args.assets,
        start_date=args.start_date,
        end_date=args.end_date,
        initial_capital=args.initial_capital,
        monthly_contribution=args.monthly_contribution,
        benchmark_ids=args.benchmarks,
        decision_profile=_profile_from_args(args),
        force_download=args.force_download,
    )
    if args.output:
        _emit(_json_text(payload), output=args.output)
    elif args.format == "json":
        print(_json_text(payload))
    else:
        print(_rankings_summary(payload))


def _direct_compare_payload(args: argparse.Namespace, catalog: dict[str, Any]) -> dict[str, Any]:
    preset: dict[str, Any] | None = None
    if args.preset:
        preset = next(
            (item for item in catalog.get("presets", []) if item.get("preset_id") == args.preset),
            None,
        )
        if preset is None:
            valid = ", ".join(item["preset_id"] for item in catalog.get("presets", []))
            raise ValueError(f"Preset desconhecido: {args.preset}. Opções: {valid}")

    def resolved(argument: str, preset_key: str, fallback: Any) -> Any:
        value = getattr(args, argument)
        if value is not None:
            return value
        if preset is not None and preset.get(preset_key) is not None:
            return preset[preset_key]
        return fallback

    return {
        "asset_ids": list(args.assets or (preset or {}).get("asset_ids", [])),
        "custom_portfolios": [],
        "start_date": resolved("start_date", "default_start_date", "2021-01-01"),
        "end_date": resolved("end_date", "default_end_date", None),
        "initial_capital": resolved("initial_capital", "default_initial_capital", 10000.0),
        "monthly_contribution": resolved(
            "monthly_contribution", "default_monthly_contribution", 0.0
        ),
        "benchmark_ids": resolved("benchmarks", "default_benchmark_ids", ["selic_cash"]),
        "fixed_income_study_mode": resolved(
            "fixed_income_mode", "default_fixed_income_study_mode", "auto"
        ),
        "fixed_income_tax_treatment": resolved(
            "tax_treatment", "default_fixed_income_tax_treatment", "gross"
        ),
        "fixed_income_window_frequency": resolved(
            "window_frequency", "default_fixed_income_window_frequency", "monthly"
        ),
        "decision_profile": _profile_from_args(args),
        "force_download": args.force_download,
    }


def _profile_from_args(args: argparse.Namespace) -> dict[str, Any]:
    return {
        "objective": args.objective,
        "horizon_years": args.horizon_years,
        "liquidity_need": args.liquidity_need,
        "mark_to_market_tolerance": args.mark_to_market_tolerance,
        "tax_view": getattr(args, "tax_treatment", None) or "gross",
        "monthly_income_target": args.monthly_income_target,
    }


def _read_structured_payload(path_value: str) -> dict[str, Any]:
    if path_value == "-":
        payload = json.load(sys.stdin)
    else:
        path = Path(path_value)
        raw = path.read_text(encoding="utf-8")
        payload = (
            yaml.safe_load(raw) if path.suffix.lower() in {".yaml", ".yml"} else json.loads(raw)
        )
    if not isinstance(payload, dict):
        raise ValueError("O arquivo de requisição deve conter um objeto JSON/YAML.")
    return payload


def _filter_catalog(
    payload: dict[str, Any], *, category: str | None, search: str | None
) -> dict[str, Any]:
    filtered = dict(payload)
    instruments = list(payload.get("instruments", []))
    if category:
        instruments = [item for item in instruments if item.get("category_id") == category]
    if search:
        needle = search.casefold()
        instruments = [
            item
            for item in instruments
            if needle
            in " ".join(
                str(item.get(key) or "")
                for key in ("instrument_id", "ticker", "label", "description")
            ).casefold()
        ]
    filtered["instruments"] = instruments
    return filtered


def _catalog_text(payload: dict[str, Any]) -> str:
    lines = ["PRESETS"]
    for item in payload.get("presets", []):
        lines.append(
            f"  {item['preset_id']:<28} {item['label']} ({len(item.get('asset_ids', []))} ativos)"
        )
    lines.extend(("", f"INSTRUMENTOS ({len(payload.get('instruments', []))})"))
    for item in payload.get("instruments", []):
        lines.append(
            f"  {item['instrument_id']:<28} {item['category_label']} | "
            f"{item['risk_label']} | {item['label']}"
        )
    return "\n".join(lines)


def _comparison_summary(payload: dict[str, Any]) -> str:
    results = list(payload.get("results", []))
    request = payload.get("request", {})
    lines = [
        "COMPARAÇÃO CONCLUÍDA",
        (
            f"Período: {request.get('start_date', '-')} a {request.get('end_date', '-')} | "
            f"Alternativas: {len(results)}"
        ),
        "",
        "RESULTADOS",
    ]
    for rank, row in enumerate(results, start=1):
        lines.append(
            f"  {rank:>2}. {row.get('label', row.get('instrument_id'))}: "
            f"{_brl(row.get('final_value'))} | "
            f"retorno {_pct(row.get('total_return_on_invested'))} | "
            f"queda {_pct(row.get('max_drawdown'))}"
        )
    warnings = list(payload.get("warnings", []))
    if warnings:
        lines.extend(("", f"Avisos: {len(warnings)} (use --format json para detalhes)"))
    lines.extend(("", "Estudo histórico; não é recomendação de investimento."))
    return "\n".join(lines)


def _rankings_summary(payload: dict[str, Any]) -> str:
    market_rankings = payload.get("market_rankings", {})
    lines = [
        str(market_rankings.get("title", "RANKINGS DE MERCADO")).upper(),
        str(market_rankings.get("universe_label", "")),
    ]
    for ranking in market_rankings.get("rankings", []):
        rows = ranking.get("rows", [])
        if not rows:
            continue
        leader = rows[0]
        lines.append(
            f"  {ranking.get('label')}: {leader.get('label')} "
            f"({leader.get('display_value', leader.get('value', '-'))})"
        )
    lines.extend(("", "Ranking histórico e didático; não é recomendação de investimento."))
    return "\n".join(lines)


def _json_text(payload: Any) -> str:
    return json.dumps(payload, indent=2, sort_keys=True, ensure_ascii=False, default=_json_default)


def _json_default(value: Any) -> str:
    if isinstance(value, (date, datetime)):
        return value.isoformat()
    return str(value)


def _emit(content: str, *, output: str | None) -> None:
    if not output:
        print(content)
        return
    output_path = Path(output)
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(content + "\n", encoding="utf-8")
    print(f"Arquivo criado: {output_path}", file=sys.stderr)


def _brl(value: Any) -> str:
    number = float(value or 0.0)
    return f"R$ {number:,.2f}".replace(",", "_").replace(".", ",").replace("_", ".")


def _pct(value: Any) -> str:
    return f"{float(value or 0.0):.1%}".replace(".", ",")

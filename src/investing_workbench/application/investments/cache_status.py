"""Cache observability helpers for the investments workspace."""

from __future__ import annotations

from datetime import UTC, datetime
from pathlib import Path
from typing import Any

import pandas as pd

_FRESH_DAYS = 7
_STALE_DAYS = 45


def build_market_data_cache_warnings(series_cache: dict[str, pd.Series]) -> list[str]:
    """Translate per-series cache receipts into concise comparison warnings."""
    warnings: list[str] = []
    publication_groups: dict[tuple[str, int, str], list[str]] = {}
    for instrument_id, series in sorted(series_cache.items()):
        receipt = series.attrs.get("market_data_cache")
        if not isinstance(receipt, dict):
            continue
        usage = str(receipt.get("usage", ""))
        if usage == "underlying_fx_proxy":
            underlying = str(receipt.get("proxy_underlying_ticker", "ativo subjacente"))
            fx = str(receipt.get("proxy_fx_ticker", "USD/BRL"))
            listed_count = int(receipt.get("listed_observation_count", 0) or 0)
            observations_label = "observação" if listed_count == 1 else "observações"
            warnings.append(
                f"{instrument_id} usou {underlying} × {fx} como proxy econômico porque a fonte "
                f"do BDR retornou só {listed_count} {observations_label}; prêmio/desconto e "
                "liquidez do BDR não são reproduzidos."
            )
            continue
        trailing_count = int(receipt.get("trailing_missing_session_count", 0) or 0)
        observed_end = receipt.get("observed_end")
        if trailing_count <= 0 or not observed_end:
            continue
        missing_unit = str(receipt.get("missing_unit", "session"))
        observed_timestamp = pd.Timestamp(str(observed_end))
        date_label = observed_timestamp.strftime("%m/%Y" if missing_unit == "month" else "%d/%m/%Y")
        if missing_unit == "month":
            sessions_label = "mês" if trailing_count == 1 else "meses"
        else:
            sessions_label = "pregão" if trailing_count == 1 else "pregões"
        if usage == "stale_if_error":
            warnings.append(
                f"{instrument_id} usou o histórico local até {date_label} porque a atualização "
                f"externa falhou; faltam {trailing_count} {sessions_label} no fim do período."
            )
        elif usage in {"cache_hit_publication_lag", "refreshed_with_publication_lag"}:
            publication_groups.setdefault((date_label, trailing_count, sessions_label), []).append(
                instrument_id
            )
    for (date_label, trailing_count, sessions_label), instrument_ids in publication_groups.items():
        instruments_label = _human_join(instrument_ids)
        verb = "usou" if len(instrument_ids) == 1 else "usaram"
        recent_label = "mais recente" if trailing_count == 1 else "mais recentes"
        warnings.append(
            f"{instruments_label} {verb} dados até {date_label}; a fonte ainda não disponibilizou "
            f"{trailing_count} {sessions_label} {recent_label}."
        )
    return warnings


def _human_join(values: list[str]) -> str:
    if len(values) <= 1:
        return values[0] if values else ""
    if len(values) == 2:
        return " e ".join(values)
    return f"{', '.join(values[:-1])} e {values[-1]}"


def build_investment_cache_status(
    *,
    data_dir: Path,
    fixed_income_dir: Path,
    tesouro_direto_dir: Path,
    fixed_income_backtest: dict[str, Any] | None,
) -> dict[str, Any]:
    """Describe local cache readiness for investment comparisons."""

    checked_at = datetime.now(UTC)
    caches = [
        _directory_cache(
            cache_id="listed_assets",
            label="Ativos listados e ETFs/FIIs/BDRs",
            path=data_dir,
            patterns=("*.parquet", "*.csv"),
            checked_at=checked_at,
            cold_start_note=(
                "Ativos listados podem baixar series historicas quando ainda nao ha arquivo local."
            ),
            refresh_hint=(
                "Atualize quando for comparar janelas muito recentes, ETFs/FIIs novos ou "
                "ativos que acabaram de entrar no catalogo."
            ),
        ),
        _directory_cache(
            cache_id="fixed_income_indexes",
            label="Indices de renda fixa",
            path=fixed_income_dir,
            patterns=("*.parquet", "*.csv"),
            checked_at=checked_at,
            cold_start_note=(
                "Estudos IDkA/CDI podem preparar cotacoes antes de calcular janelas moveis."
            ),
            refresh_hint=(
                "Atualize antes de estudos de renda fixa recentes ou quando janelas rolling "
                "ficarem divergentes de fontes oficiais."
            ),
        ),
        _directory_cache(
            cache_id="tesouro_direto",
            label="Tesouro Direto",
            path=tesouro_direto_dir,
            patterns=("*.parquet", "*.csv"),
            checked_at=checked_at,
            cold_start_note=(
                "Tesouro Direto pode carregar o historico oficial de precos e taxas "
                "no primeiro uso."
            ),
            refresh_hint=(
                "Atualize quando a comparacao depender de precos/taxas recentes do Tesouro "
                "ou quando houver vencimentos novos."
            ),
        ),
    ]
    used_cache_ids = _used_cache_ids(fixed_income_backtest)
    for item in caches:
        item["used_in_current_result"] = item["cache_id"] in used_cache_ids

    missing_current = [
        item["label"]
        for item in caches
        if item["used_in_current_result"] and item["file_count"] == 0
    ]
    status = "warm" if not missing_current else "cold_start_possible"

    return {
        "title": "Cache e preparacao dos dados",
        "plain_language_summary": (
            "Este bloco mostra se os dados historicos usados pela comparacao ja parecem "
            "preparados localmente ou se uma proxima rodada pode exigir download/processamento."
        ),
        "status": status,
        "status_label": "cache preparado" if status == "warm" else "cold start possivel",
        "checked_at": checked_at,
        "caches": caches,
        "takeaways": _cache_takeaways(caches, missing_current),
    }


def _directory_cache(
    *,
    cache_id: str,
    label: str,
    path: Path,
    patterns: tuple[str, ...],
    checked_at: datetime,
    cold_start_note: str,
    refresh_hint: str,
) -> dict[str, Any]:
    files = _matching_files(path, patterns)
    latest_file = max(files, key=lambda item: item.stat().st_mtime, default=None)
    latest_at_dt = (
        datetime.fromtimestamp(latest_file.stat().st_mtime, tz=UTC) if latest_file else None
    )
    latest_at = latest_at_dt.isoformat() if latest_at_dt else None
    age_days = (checked_at - latest_at_dt).days if latest_at_dt else None
    freshness_status, freshness_label = _freshness(age_days)
    total_bytes = sum(item.stat().st_size for item in files)
    return {
        "cache_id": cache_id,
        "label": label,
        "path": str(path),
        "patterns": list(patterns),
        "exists": path.exists(),
        "file_count": len(files),
        "total_size_bytes": total_bytes,
        "latest_file_name": latest_file.name if latest_file else None,
        "latest_file_at": latest_at,
        "age_days": age_days,
        "freshness_status": freshness_status,
        "freshness_label": freshness_label,
        "status": "warm" if files else "empty",
        "status_label": "com arquivos locais" if files else "sem arquivos locais",
        "cold_start_note": cold_start_note,
        "refresh_hint": refresh_hint,
    }


def _matching_files(path: Path, patterns: tuple[str, ...]) -> list[Path]:
    if not path.exists():
        return []
    files: list[Path] = []
    for pattern in patterns:
        files.extend(item for item in path.glob(pattern) if item.is_file())
    return sorted(set(files))


def _used_cache_ids(fixed_income_backtest: dict[str, Any] | None) -> set[str]:
    used = {"listed_assets"}
    if fixed_income_backtest is None:
        return used
    study_ids = {
        str(item.get("study_id"))
        for item in fixed_income_backtest.get("studies", [])
        if isinstance(item, dict)
    }
    if "index_duration" in study_ids:
        used.add("fixed_income_indexes")
    if "retail_treasury" in study_ids:
        used.update({"fixed_income_indexes", "tesouro_direto"})
    return used


def _freshness(age_days: int | None) -> tuple[str, str]:
    if age_days is None:
        return "empty", "sem historico local"
    if age_days <= _FRESH_DAYS:
        return "fresh", "atualizado recentemente"
    if age_days <= _STALE_DAYS:
        return "stale", "pode precisar atualizar"
    return "old", "provavelmente defasado"


def _cache_takeaways(
    caches: list[dict[str, Any]],
    missing_current: list[str],
) -> list[str]:
    if missing_current:
        return [
            (
                "A comparacao atual usa dados que podem exigir preparacao local: "
                + ", ".join(missing_current)
                + "."
            ),
            "Depois do primeiro preparo, as proximas rodadas tendem a ficar mais rapidas.",
        ]
    warm_count = sum(1 for item in caches if item["file_count"] > 0)
    stale_count = sum(1 for item in caches if item["freshness_status"] in {"stale", "old"})
    if stale_count:
        return [
            f"{warm_count} de {len(caches)} grupos de cache ja tem arquivos locais.",
            (
                f"{stale_count} grupo(s) tem arquivos que podem merecer atualizacao "
                "antes de estudos recentes."
            ),
        ]
    return [
        f"{warm_count} de {len(caches)} grupos de cache ja tem arquivos locais.",
        "Caches locais reduzem cold start, mas ainda podem precisar de atualizacao futura.",
    ]

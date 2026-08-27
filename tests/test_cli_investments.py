from __future__ import annotations

import json
from datetime import UTC, datetime
from types import SimpleNamespace
from unittest.mock import patch

import pytest

from src.investing_workbench.interfaces.cli.main import main


class _InvestmentServiceStub:
    def __init__(self) -> None:
        self.compare_kwargs: dict[str, object] | None = None

    def list_catalog(self) -> dict[str, object]:
        return {
            "generated_at": datetime(2026, 8, 27, tzinfo=UTC),
            "categories": [{"category_id": "cash", "label": "Caixa", "count": 1}],
            "presets": [
                {
                    "preset_id": "first_steps",
                    "label": "Primeiros passos",
                    "asset_ids": ["SELIC_PROXY", "BOVA11"],
                    "default_start_date": "2022-01-01",
                    "default_end_date": None,
                    "default_initial_capital": 5000.0,
                    "default_monthly_contribution": 250.0,
                    "default_benchmark_ids": ["selic_cash"],
                    "default_fixed_income_study_mode": None,
                    "default_fixed_income_tax_treatment": None,
                    "default_fixed_income_window_frequency": None,
                }
            ],
            "instruments": [
                {
                    "instrument_id": "SELIC_PROXY",
                    "ticker": None,
                    "label": "SELIC",
                    "description": "Caixa pós-fixado",
                    "category_id": "cash",
                    "category_label": "Caixa",
                    "risk_label": "Baixo",
                },
                {
                    "instrument_id": "BOVA11",
                    "ticker": "BOVA11.SA",
                    "label": "Bolsa Brasil",
                    "description": "ETF amplo",
                    "category_id": "equities",
                    "category_label": "Ações",
                    "risk_label": "Alto",
                },
            ],
        }

    def compare(self, **kwargs: object) -> dict[str, object]:
        self.compare_kwargs = kwargs
        return {
            "generated_at": datetime(2026, 8, 27, tzinfo=UTC),
            "request": {
                "start_date": kwargs["start_date"],
                "end_date": "2026-08-27",
            },
            "results": [
                {
                    "instrument_id": "SELIC_PROXY",
                    "label": "SELIC",
                    "final_value": 15000.0,
                    "total_return_on_invested": 0.15,
                    "max_drawdown": -0.01,
                }
            ],
            "warnings": [],
        }

    def build_market_rankings_snapshot(self, **_: object) -> dict[str, object]:
        return {
            "market_rankings": {
                "title": "Rankings de mercado",
                "universe_label": "2 alternativas selecionadas",
                "rankings": [
                    {
                        "label": "Retorno no período",
                        "rows": [{"label": "Bolsa Brasil", "display_value": "18,0%"}],
                    }
                ],
            },
            "warnings": [],
        }


def _services(stub: _InvestmentServiceStub) -> SimpleNamespace:
    return SimpleNamespace(investment_comparison_service=stub)


def test_investments_catalog_supports_search_and_json(capsys) -> None:
    stub = _InvestmentServiceStub()
    with patch(
        "src.investing_workbench.interfaces.cli.main.build_services",
        return_value=_services(stub),
    ):
        main(["investments", "catalog", "--search", "bova", "--format", "json"])

    payload = json.loads(capsys.readouterr().out)
    assert [item["instrument_id"] for item in payload["instruments"]] == ["BOVA11"]
    assert payload["generated_at"] == "2026-08-27T00:00:00+00:00"


def test_investments_compare_resolves_preset_defaults(capsys) -> None:
    stub = _InvestmentServiceStub()
    with patch(
        "src.investing_workbench.interfaces.cli.main.build_services",
        return_value=_services(stub),
    ):
        main(["investments", "compare", "--preset", "first_steps"])

    output = capsys.readouterr().out
    assert "COMPARAÇÃO CONCLUÍDA" in output
    assert "SELIC" in output
    assert stub.compare_kwargs is not None
    assert stub.compare_kwargs["asset_ids"] == ["SELIC_PROXY", "BOVA11"]
    assert stub.compare_kwargs["start_date"] == "2022-01-01"
    assert stub.compare_kwargs["initial_capital"] == 5000.0
    assert stub.compare_kwargs["monthly_contribution"] == 250.0


def test_investments_compare_writes_complete_json(tmp_path, capsys) -> None:
    stub = _InvestmentServiceStub()
    output_path = tmp_path / "reports" / "comparison.json"
    with patch(
        "src.investing_workbench.interfaces.cli.main.build_services",
        return_value=_services(stub),
    ):
        main(
            [
                "investments",
                "compare",
                "--assets",
                "SELIC_PROXY",
                "--output",
                str(output_path),
            ]
        )

    payload = json.loads(output_path.read_text(encoding="utf-8"))
    assert payload["results"][0]["instrument_id"] == "SELIC_PROXY"
    assert "Arquivo criado" in capsys.readouterr().err


def test_investments_rankings_prints_leaders(capsys) -> None:
    stub = _InvestmentServiceStub()
    with patch(
        "src.investing_workbench.interfaces.cli.main.build_services",
        return_value=_services(stub),
    ):
        main(["investments", "rankings"])

    output = capsys.readouterr().out
    assert "RANKINGS DE MERCADO" in output
    assert "Bolsa Brasil" in output


def test_investments_compare_rejects_unknown_request_fields(tmp_path, capsys) -> None:
    request_path = tmp_path / "comparison.json"
    request_path.write_text(
        json.dumps({"asset_ids": ["SELIC_PROXY"], "unexpected": True}),
        encoding="utf-8",
    )
    stub = _InvestmentServiceStub()
    with (
        patch(
            "src.investing_workbench.interfaces.cli.main.build_services",
            return_value=_services(stub),
        ),
        pytest.raises(SystemExit) as exit_info,
    ):
        main(["investments", "compare", "--request", str(request_path)])

    assert exit_info.value.code == 1
    assert "unexpected" in capsys.readouterr().err
    assert stub.compare_kwargs is None

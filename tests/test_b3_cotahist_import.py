"""Official B3 COTAHIST fixed-width import and assurance receipts."""

from __future__ import annotations

import zipfile
from pathlib import Path

import pandas as pd
import pytest

from src.investing_workbench.application.datasets import B3CotahistImportService
from src.investing_workbench.application.runs import BacktestRequest, RunBacktestService
from src.investing_workbench.infrastructure.persistence import LocalRunsRepository


def _field(line: list[str], start: int, end: int, value: str) -> None:
    width = end - start
    line[start:end] = list(value[:width].ljust(width))


def _numeric(line: list[str], start: int, end: int, value: int) -> None:
    line[start:end] = list(str(value).zfill(end - start))


def _row(date: str, close_cents: int) -> str:
    line = list(" " * 245)
    _field(line, 0, 2, "01")
    _field(line, 2, 10, date)
    _field(line, 10, 12, "02")
    _field(line, 12, 24, "PETR4")
    _field(line, 24, 27, "010")
    _field(line, 27, 39, "PETROBRAS")
    _field(line, 39, 49, "PN")
    _field(line, 52, 56, "R$")
    _numeric(line, 56, 69, close_cents - 20)
    _numeric(line, 69, 82, close_cents + 30)
    _numeric(line, 82, 95, close_cents - 50)
    _numeric(line, 95, 108, close_cents - 5)
    _numeric(line, 108, 121, close_cents)
    _numeric(line, 147, 152, 123)
    _numeric(line, 152, 170, 100_000)
    _numeric(line, 170, 188, close_cents * 100_000)
    _field(line, 230, 242, "BRPETRACNPR6")
    return "".join(line)


def test_cotahist_import_builds_authoritative_point_in_time_bundle(tmp_path: Path) -> None:
    archive = tmp_path / "COTAHIST_A2025.ZIP"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as bundle:
        bundle.writestr(
            "COTAHIST_A2025.TXT",
            "\r\n".join([_row("20250102", 3_800), _row("20250103", 3_850)]),
        )
    output = tmp_path / "petr4.parquet"

    result = B3CotahistImportService().import_archive(
        archive_path=archive,
        ticker="PETR4.SA",
        output_path=output,
    )
    frame = pd.read_parquet(output)

    assert result["audit"]["status"] == "passed"
    assert result["audit"]["observed_level"] == "authoritative_point_in_time"
    assert result["row_count"] == 2
    assert list(frame["Close"]) == [38.0, 38.5]
    assert list(frame["Volume"]) == [100_000, 100_000]
    assert "Available At" in frame.columns
    assert any("corporate-action" in item for item in result["limitations"])

    run_service = RunBacktestService(
        runs_repository=LocalRunsRepository(base_dir=tmp_path / "runs")
    )
    response = run_service.run(
        BacktestRequest(
            config_path="configs/test.yaml",
            strategies=["Buy & Hold"],
            start_date="2025-01-02",
            end_date="2025-01-04",
            data_source="PETR4",
            data_interval="1d",
            cache_path=str(output),
            data_manifest_path=result["manifest_path"],
            data_assurance_requirement="authoritative_point_in_time",
        )
    )

    assert response.run_info is not None
    assert response.run_info["data_assurance"]["requirement_met"] is True
    assert any("corporate actions" in warning for warning in response.warnings)


def test_cotahist_import_refuses_non_parquet_output(tmp_path: Path) -> None:
    archive = tmp_path / "COTAHIST_A2025.ZIP"
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as bundle:
        bundle.writestr("COTAHIST_A2025.TXT", _row("20250102", 3_800))

    with pytest.raises(ValueError, match=".parquet"):
        B3CotahistImportService().import_archive(
            archive_path=archive,
            ticker="PETR4",
            output_path=tmp_path / "petr4.csv",
        )

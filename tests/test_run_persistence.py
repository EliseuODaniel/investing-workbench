"""Tests for persisted run manifests and artifacts."""

from __future__ import annotations

import json
from datetime import datetime
from pathlib import Path

import pytest

from src.api.models import BacktestRequest
from src.investing_workbench.application.runs import RunBacktestService
from src.investing_workbench.domain.runs import RunManifest
from src.investing_workbench.infrastructure.persistence import LocalRunsRepository


def test_run_service_persists_manifest_and_response(tmp_path: Path) -> None:
    repository = LocalRunsRepository(base_dir=tmp_path)
    service = RunBacktestService(runs_repository=repository)

    response = service.run(
        BacktestRequest(
            config_path="configs/test.yaml",
            start_date="2023-01-01",
            end_date="2023-01-10",
            initial_capital=10000.0,
        )
    )

    assert response.run_info is not None
    run_id = response.run_info["run_id"]
    artifact_dir = tmp_path / run_id
    manifest_path = artifact_dir / "manifest.json"
    response_path = artifact_dir / "response.json"
    config_snapshot_path = artifact_dir / "config_resolved.json"
    data_profile_path = artifact_dir / "data_profile.json"
    report_path = artifact_dir / "report.html"
    data_snapshot_path = artifact_dir / "data_snapshot.parquet"
    integrity_path = artifact_dir / "integrity.json"

    assert artifact_dir.exists()
    assert manifest_path.exists()
    assert response_path.exists()
    assert config_snapshot_path.exists()
    assert data_profile_path.exists()
    assert report_path.exists()
    assert data_snapshot_path.exists()
    assert integrity_path.exists()

    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    response_payload = json.loads(response_path.read_text(encoding="utf-8"))
    config_snapshot = json.loads(config_snapshot_path.read_text(encoding="utf-8"))
    data_profile = json.loads(data_profile_path.read_text(encoding="utf-8"))
    report_html = report_path.read_text(encoding="utf-8")

    assert manifest["run_id"] == run_id
    assert manifest["config_path"] == "configs/test.yaml"
    assert "strategy_names" in manifest
    assert manifest["config_snapshot_path"].endswith("config_resolved.json")
    assert manifest["data_profile_path"].endswith("data_profile.json")
    assert manifest["data_fingerprint"] == data_profile["data_fingerprint"]
    assert manifest["data_snapshot_path"].endswith("data_snapshot.parquet")
    assert manifest["config_fingerprint"]
    assert manifest["provenance"]["source_revision"]
    assert manifest["methodology_version"] == "causal-execution-v2"
    assert manifest["execution_policy"] == "next_open_for_close_signals_and_gap_aware_limits"
    assert response_payload["run_info"]["run_id"] == run_id
    assert response_payload["run_info"]["data_fingerprint"] == data_profile["data_fingerprint"]
    assert response_payload["run_info"]["methodology_version"] == "causal-execution-v2"
    assert response_payload["run_info"]["report_path"].endswith("report.html")
    assert "warnings" in response_payload
    first_result = next(iter(response_payload["results"].values()))
    assert "execution_summary" in first_result
    assert "warnings" in first_result
    assert config_snapshot["backtest"]["start_date"] == "2023-01-01"
    assert data_profile["row_count"] > 0
    assert data_profile["calendar"]["name"] == "24/7"
    assert data_profile["calendar"]["coverage_ratio"] == 1.0
    readiness = data_profile["research_readiness"]
    assert readiness["level"] == "exploratory"
    assert readiness["promotion_allowed"] is False
    assert "live_or_paper_reconciliation" in readiness["blocking_checks"]
    assert response_payload["run_info"]["research_readiness"] == readiness
    assert repository.verify_run_integrity(run_id)["verified"] is True
    assert len(repository.get_data_snapshot(run_id)) == data_profile["row_count"]
    assert run_id in report_html


def test_run_integrity_detects_artifact_tampering(tmp_path: Path) -> None:
    repository = LocalRunsRepository(base_dir=tmp_path)
    service = RunBacktestService(runs_repository=repository)
    response = service.run(BacktestRequest(config_path="configs/test.yaml"))
    run_id = response.run_info["run_id"]

    response_path = tmp_path / run_id / "response.json"
    response_path.write_text("{}", encoding="utf-8")

    integrity = repository.verify_run_integrity(run_id)
    assert integrity["verified"] is False
    assert integrity["status"] == "failed"
    assert integrity["files"]["response.json"]["matches"] is False


def test_run_repository_refuses_to_overwrite_an_existing_bundle(tmp_path: Path) -> None:
    repository = LocalRunsRepository(base_dir=tmp_path)
    service = RunBacktestService(runs_repository=repository)
    response = service.run(BacktestRequest(config_path="configs/test.yaml"))
    run_id = response.run_info["run_id"]
    manifest = repository.get_manifest(run_id)

    persisted_manifest = RunManifest(
        **{
            **manifest,
            "created_at": datetime.fromisoformat(manifest["created_at"]),
        }
    )
    with pytest.raises(FileExistsError, match="immutable"):
        repository.persist_run(
            manifest=persisted_manifest,
            response=response,
            config_snapshot=repository.get_config_snapshot(run_id),
            data_profile=repository.get_data_profile(run_id),
            data_snapshot=repository.get_data_snapshot(run_id),
            report_html=repository.get_html_report(run_id),
        )


def test_run_manifest_and_response_can_be_read_via_repository(tmp_path: Path) -> None:
    repository = LocalRunsRepository(base_dir=tmp_path)
    service = RunBacktestService(runs_repository=repository)

    response = service.run(BacktestRequest(config_path="configs/test.yaml"))
    run_id = response.run_info["run_id"]

    manifest = repository.get_manifest(run_id)
    response_payload = repository.get_response_payload(run_id)
    config_snapshot = repository.get_config_snapshot(run_id)
    data_profile = repository.get_data_profile(run_id)

    assert manifest["run_id"] == run_id
    assert response_payload["run_info"]["run_id"] == run_id
    assert "warnings" in response_payload
    assert config_snapshot["strategies"]
    assert data_profile["data_fingerprint"]


def test_run_repository_lists_runs_and_builds_csv(tmp_path: Path) -> None:
    repository = LocalRunsRepository(base_dir=tmp_path)
    service = RunBacktestService(runs_repository=repository)

    response = service.run(BacktestRequest(config_path="configs/test.yaml"))
    run_id = response.run_info["run_id"]
    listed_runs = repository.list_runs()
    csv_content = repository.build_trades_csv(run_id, next(iter(response.results.keys())))

    assert listed_runs[0]["run_id"] == run_id
    assert "timestamp,action,price,quantity,layer,pnl" in csv_content


def test_run_repository_finds_latest_strategy_and_html_report(tmp_path: Path) -> None:
    repository = LocalRunsRepository(base_dir=tmp_path)
    service = RunBacktestService(runs_repository=repository)

    response = service.run(BacktestRequest(config_path="configs/test.yaml"))
    run_id = response.run_info["run_id"]
    strategy_name = next(iter(response.results.keys()))

    latest_run_id = repository.find_latest_run_id_for_strategy(strategy_name)
    html_report = repository.get_html_report(run_id)

    assert latest_run_id == run_id
    assert "<html" in html_report.lower()

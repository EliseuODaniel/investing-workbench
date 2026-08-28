"""Concurrency and compatibility tests for transactional async job metadata."""

from __future__ import annotations

import json
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Barrier

import pytest

from src.investing_workbench.application.backtest_jobs import BacktestJobService
from src.investing_workbench.infrastructure.persistence import (
    ExecutionLeaseLostError,
    LocalBacktestJobsRepository,
)


def _job_payload(
    job_id: str = "job_test",
    *,
    status: str = "queued",
    idempotency_key: str | None = None,
) -> dict[str, object]:
    payload: dict[str, object] = {
        "job_id": job_id,
        "job_type": "backtest",
        "status": status,
        "created_at": "2026-08-28T12:00:00+00:00",
        "updated_at": "2026-08-28T12:00:00+00:00",
        "started_at": None,
        "finished_at": None,
        "attempt_count": 1,
        "cancel_requested": False,
        "request_payload": {"config_path": "configs/test.yaml"},
        "progress": {
            "phase": status,
            "message": status,
            "percent": 0.0,
            "updated_at": "2026-08-28T12:00:00+00:00",
        },
        "worker_id": None,
        "run_id": None,
        "result_available": False,
        "error": None,
        "events": [],
    }
    if idempotency_key is not None:
        payload["idempotency_key"] = idempotency_key
    return payload


def test_only_one_repository_instance_can_claim_a_job(tmp_path: Path) -> None:
    base_dir = tmp_path / "jobs"
    LocalBacktestJobsRepository(base_dir).persist_job(_job_payload())
    barrier = Barrier(2)

    def claim(worker_id: str) -> object:
        repository = LocalBacktestJobsRepository(base_dir)
        barrier.wait()
        return repository.acquire_execution_lock("job_test", worker_id)

    with ThreadPoolExecutor(max_workers=2) as executor:
        leases = list(executor.map(claim, ["worker_a", "worker_b"]))

    assert sum(lease is not None for lease in leases) == 1


def test_expired_lease_is_reclaimable_and_old_token_is_fenced(tmp_path: Path) -> None:
    repository = LocalBacktestJobsRepository(
        tmp_path / "jobs",
        lease_duration_seconds=0.05,
    )
    repository.persist_job(_job_payload())
    old_lease = repository.acquire_execution_lock("job_test", "worker_old")
    assert old_lease is not None

    time.sleep(0.07)
    new_lease = repository.acquire_execution_lock("job_test", "worker_new")
    assert new_lease is not None
    assert repository.release_execution_lock(old_lease) is False

    stale_payload = repository.get_job("job_test")
    stale_payload["status"] = "completed"
    with pytest.raises(ExecutionLeaseLostError):
        repository.persist_job(stale_payload, lease=old_lease)

    repository.mutate_job(
        "job_test",
        lambda payload: payload.update({"status": "running"}),
        lease=new_lease,
    )
    assert repository.get_job("job_test")["status"] == "running"


def test_live_lease_is_not_recovered_by_a_second_service(tmp_path: Path) -> None:
    repository = LocalBacktestJobsRepository(tmp_path / "jobs")
    repository.persist_job(_job_payload(status="running"))
    lease = repository.acquire_execution_lock("job_test", "worker_live")
    assert lease is not None

    BacktestJobService(
        jobs_repository=LocalBacktestJobsRepository(tmp_path / "jobs"),
        execution_mode="detached",
        autostart=False,
    )
    untouched = repository.get_job("job_test")
    assert untouched["status"] == "running"
    assert untouched["attempt_count"] == 1

    assert repository.release_execution_lock(lease) is True
    BacktestJobService(
        jobs_repository=LocalBacktestJobsRepository(tmp_path / "jobs"),
        execution_mode="detached",
        autostart=False,
    )
    recovered = repository.get_job("job_test")
    assert recovered["status"] == "queued"
    assert recovered["attempt_count"] == 2


def test_explicit_idempotency_key_reuses_the_original_job(tmp_path: Path) -> None:
    service = BacktestJobService(
        jobs_repository=LocalBacktestJobsRepository(tmp_path / "jobs"),
        execution_mode="detached",
        autostart=False,
    )

    first = service.create_job(
        {"config_path": "configs/test.yaml"},
        idempotency_key="request-123",
    )
    repeated = service.create_job(
        {"config_path": "configs/test.yaml"},
        idempotency_key="request-123",
    )

    assert repeated["job_id"] == first["job_id"]
    assert len(service.list_jobs()) == 1
    with pytest.raises(ValueError, match="different request"):
        service.create_job(
            {"config_path": "configs/alternative.yaml"},
            idempotency_key="request-123",
        )


def test_legacy_json_manifests_are_imported_once(tmp_path: Path) -> None:
    base_dir = tmp_path / "jobs"
    artifact_dir = base_dir / "job_legacy"
    artifact_dir.mkdir(parents=True)
    (artifact_dir / "manifest.json").write_text(
        json.dumps(_job_payload("job_legacy")),
        encoding="utf-8",
    )

    repository = LocalBacktestJobsRepository(base_dir)

    assert repository.get_job("job_legacy")["job_id"] == "job_legacy"
    assert repository.database_path.exists()

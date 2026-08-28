"""Transactional persistence and execution leases for asynchronous jobs."""

from __future__ import annotations

import json
import logging
import sqlite3
from collections.abc import Iterator
from contextlib import closing, contextmanager
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from pathlib import Path
from threading import Event, Thread
from typing import Any, Callable
from uuid import uuid4

logger = logging.getLogger(__name__)


class ExecutionLeaseLostError(RuntimeError):
    """Raised when a stale worker tries to mutate a job it no longer owns."""


@dataclass(frozen=True, slots=True)
class ExecutionLease:
    """Opaque fencing token proving temporary ownership of one job."""

    job_id: str
    worker_id: str
    token: str


class LocalBacktestJobsRepository:
    """Store job metadata transactionally in a local SQLite database.

    Existing JSON manifests are imported once for backward compatibility. New writes use
    SQLite so job claims and lease recovery remain safe across threads and processes.
    """

    def __init__(
        self,
        base_dir: Path | str = "runs/jobs",
        *,
        lease_duration_seconds: float = 30.0,
    ) -> None:
        if lease_duration_seconds <= 0:
            raise ValueError("lease_duration_seconds must be positive")
        self.base_dir = Path(base_dir)
        self.base_dir.mkdir(parents=True, exist_ok=True)
        self.database_path = self.base_dir / "jobs.sqlite3"
        self.lease_duration_seconds = lease_duration_seconds
        self._initialize_database()
        self._import_legacy_manifests()

    def create_job(self, job_payload: dict[str, Any]) -> tuple[dict[str, Any], bool]:
        """Create one job atomically, deduplicating an explicit idempotency key."""
        job_id = str(job_payload["job_id"])
        idempotency_key = self._idempotency_key(job_payload)
        serialized = self._serialize(job_payload)
        with self._write_transaction() as connection:
            if idempotency_key is not None:
                existing = connection.execute(
                    "SELECT payload_json FROM jobs WHERE idempotency_key = ?",
                    (idempotency_key,),
                ).fetchone()
                if existing is not None:
                    return self._deserialize(str(existing[0])), False

            connection.execute(
                """
                INSERT INTO jobs (
                    job_id, payload_json, status, created_at, updated_at,
                    idempotency_key, revision
                ) VALUES (?, ?, ?, ?, ?, ?, 1)
                """,
                (
                    job_id,
                    serialized,
                    str(job_payload.get("status", "")),
                    str(job_payload.get("created_at", "")),
                    str(job_payload.get("updated_at", "")),
                    idempotency_key,
                ),
            )
        return job_payload, True

    def persist_job(
        self,
        job_payload: dict[str, Any],
        *,
        lease: ExecutionLease | None = None,
    ) -> dict[str, Any]:
        """Insert or update one job, optionally fenced by its active lease."""
        job_id = str(job_payload["job_id"])
        serialized = self._serialize(job_payload)
        now = self._now()
        with self._write_transaction() as connection:
            row = connection.execute(
                "SELECT lease_token, lease_expires_at FROM jobs WHERE job_id = ?",
                (job_id,),
            ).fetchone()
            if row is None:
                if lease is not None:
                    raise ExecutionLeaseLostError(f"Execution lease lost for job '{job_id}'")
                connection.execute(
                    """
                    INSERT INTO jobs (
                        job_id, payload_json, status, created_at, updated_at,
                        idempotency_key, revision
                    ) VALUES (?, ?, ?, ?, ?, ?, 1)
                    """,
                    (
                        job_id,
                        serialized,
                        str(job_payload.get("status", "")),
                        str(job_payload.get("created_at", "")),
                        str(job_payload.get("updated_at", "")),
                        self._idempotency_key(job_payload),
                    ),
                )
                return job_payload

            if lease is not None and (row[0] != lease.token or not row[1] or str(row[1]) <= now):
                raise ExecutionLeaseLostError(f"Execution lease lost for job '{job_id}'")

            connection.execute(
                """
                UPDATE jobs
                SET payload_json = ?, status = ?, created_at = ?, updated_at = ?,
                    idempotency_key = ?, revision = revision + 1
                WHERE job_id = ?
                """,
                (
                    serialized,
                    str(job_payload.get("status", "")),
                    str(job_payload.get("created_at", "")),
                    str(job_payload.get("updated_at", "")),
                    self._idempotency_key(job_payload),
                    job_id,
                ),
            )
        return job_payload

    def mutate_job(
        self,
        job_id: str,
        mutation: Callable[[dict[str, Any]], None],
        *,
        lease: ExecutionLease | None = None,
    ) -> dict[str, Any]:
        """Apply a read-modify-write mutation inside one immediate transaction."""
        now = self._now()
        with self._write_transaction() as connection:
            row = connection.execute(
                """
                SELECT payload_json, lease_token, lease_expires_at
                FROM jobs WHERE job_id = ?
                """,
                (job_id,),
            ).fetchone()
            if row is None:
                raise FileNotFoundError(f"Backtest job not found: {job_id}")
            if lease is not None and (row[1] != lease.token or not row[2] or str(row[2]) <= now):
                raise ExecutionLeaseLostError(f"Execution lease lost for job '{job_id}'")

            payload = self._deserialize(str(row[0]))
            mutation(payload)
            connection.execute(
                """
                UPDATE jobs
                SET payload_json = ?, status = ?, created_at = ?, updated_at = ?,
                    idempotency_key = ?, revision = revision + 1
                WHERE job_id = ?
                """,
                (
                    self._serialize(payload),
                    str(payload.get("status", "")),
                    str(payload.get("created_at", "")),
                    str(payload.get("updated_at", "")),
                    self._idempotency_key(payload),
                    job_id,
                ),
            )
        return payload

    def mutate_job_if_unleased(
        self,
        job_id: str,
        mutation: Callable[[dict[str, Any]], None],
    ) -> dict[str, Any] | None:
        """Mutate a recoverable job only when no worker owns a live lease."""
        now = self._now()
        with self._write_transaction() as connection:
            row = connection.execute(
                """
                SELECT payload_json, lease_token, lease_expires_at
                FROM jobs WHERE job_id = ?
                """,
                (job_id,),
            ).fetchone()
            if row is None:
                raise FileNotFoundError(f"Backtest job not found: {job_id}")
            if row[1] is not None and row[2] is not None and str(row[2]) > now:
                return None

            payload = self._deserialize(str(row[0]))
            mutation(payload)
            connection.execute(
                """
                UPDATE jobs
                SET payload_json = ?, status = ?, created_at = ?, updated_at = ?,
                    idempotency_key = ?, revision = revision + 1,
                    lease_token = NULL, lease_worker_id = NULL, lease_expires_at = NULL
                WHERE job_id = ?
                """,
                (
                    self._serialize(payload),
                    str(payload.get("status", "")),
                    str(payload.get("created_at", "")),
                    str(payload.get("updated_at", "")),
                    self._idempotency_key(payload),
                    job_id,
                ),
            )
        return payload

    def get_job(self, job_id: str) -> dict[str, Any]:
        """Load one persisted job manifest."""
        with closing(self._connect()) as connection:
            row = connection.execute(
                "SELECT payload_json FROM jobs WHERE job_id = ?",
                (job_id,),
            ).fetchone()
        if row is None:
            raise FileNotFoundError(f"Backtest job not found: {job_id}")
        return self._deserialize(str(row[0]))

    def list_jobs(self) -> list[dict[str, Any]]:
        """List persisted jobs from newest to oldest."""
        with closing(self._connect()) as connection:
            rows = connection.execute(
                "SELECT payload_json FROM jobs ORDER BY created_at DESC, job_id DESC"
            ).fetchall()
        return [self._deserialize(str(row[0])) for row in rows]

    def acquire_execution_lock(self, job_id: str, worker_id: str) -> ExecutionLease | None:
        """Atomically acquire an expiring execution lease for one job."""
        now = self._now()
        expires_at = self._expires_at()
        token = uuid4().hex
        with self._write_transaction() as connection:
            cursor = connection.execute(
                """
                UPDATE jobs
                SET lease_token = ?, lease_worker_id = ?, lease_expires_at = ?
                WHERE job_id = ?
                  AND (lease_token IS NULL OR lease_expires_at IS NULL OR lease_expires_at <= ?)
                """,
                (token, worker_id, expires_at, job_id, now),
            )
            if cursor.rowcount != 1:
                return None
        return ExecutionLease(job_id=job_id, worker_id=worker_id, token=token)

    def renew_execution_lease(self, lease: ExecutionLease) -> bool:
        """Extend a lease only when its fencing token still owns the job."""
        now = self._now()
        with self._write_transaction() as connection:
            cursor = connection.execute(
                """
                UPDATE jobs
                SET lease_expires_at = ?
                WHERE job_id = ? AND lease_token = ? AND lease_expires_at > ?
                """,
                (self._expires_at(), lease.job_id, lease.token, now),
            )
            return cursor.rowcount == 1

    def release_execution_lock(self, lease: ExecutionLease) -> bool:
        """Release a lease only when the caller presents its fencing token."""
        with self._write_transaction() as connection:
            cursor = connection.execute(
                """
                UPDATE jobs
                SET lease_token = NULL, lease_worker_id = NULL, lease_expires_at = NULL
                WHERE job_id = ? AND lease_token = ?
                """,
                (lease.job_id, lease.token),
            )
            return cursor.rowcount == 1

    def has_active_execution_lease(self, job_id: str) -> bool:
        """Return whether another worker currently has a non-expired lease."""
        with closing(self._connect()) as connection:
            row = connection.execute(
                """
                SELECT 1 FROM jobs
                WHERE job_id = ? AND lease_token IS NOT NULL AND lease_expires_at > ?
                """,
                (job_id, self._now()),
            ).fetchone()
        return row is not None

    @contextmanager
    def lease_heartbeat(self, lease: ExecutionLease) -> Iterator[None]:
        """Keep a lease alive until the guarded execution leaves the context."""
        stopped = Event()
        interval = max(0.05, self.lease_duration_seconds / 3.0)

        def heartbeat() -> None:
            while not stopped.wait(interval):
                try:
                    if not self.renew_execution_lease(lease):
                        logger.warning("Execution lease lost for job %s", lease.job_id)
                        return
                except sqlite3.Error:
                    logger.exception("Could not renew execution lease for job %s", lease.job_id)

        thread = Thread(
            target=heartbeat,
            name=f"job-lease-{lease.job_id}",
            daemon=True,
        )
        thread.start()
        try:
            yield
        finally:
            stopped.set()
            thread.join(timeout=min(interval, 1.0))

    def _initialize_database(self) -> None:
        with closing(self._connect()) as connection:
            connection.execute("PRAGMA journal_mode = WAL")
            connection.execute("PRAGMA synchronous = NORMAL")
            connection.executescript("""
                CREATE TABLE IF NOT EXISTS jobs (
                    job_id TEXT PRIMARY KEY,
                    payload_json TEXT NOT NULL,
                    status TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    idempotency_key TEXT,
                    revision INTEGER NOT NULL DEFAULT 1,
                    lease_token TEXT,
                    lease_worker_id TEXT,
                    lease_expires_at TEXT
                );
                CREATE INDEX IF NOT EXISTS jobs_status_created_idx
                    ON jobs(status, created_at);
                CREATE UNIQUE INDEX IF NOT EXISTS jobs_idempotency_key_idx
                    ON jobs(idempotency_key) WHERE idempotency_key IS NOT NULL;
                """)

    def _import_legacy_manifests(self) -> None:
        for manifest_path in self.base_dir.glob("*/manifest.json"):
            try:
                payload = json.loads(manifest_path.read_text(encoding="utf-8"))
                if not isinstance(payload, dict) or "job_id" not in payload:
                    continue
                with self._write_transaction() as connection:
                    connection.execute(
                        """
                        INSERT OR IGNORE INTO jobs (
                            job_id, payload_json, status, created_at, updated_at,
                            idempotency_key, revision
                        ) VALUES (?, ?, ?, ?, ?, ?, 1)
                        """,
                        (
                            str(payload["job_id"]),
                            self._serialize(payload),
                            str(payload.get("status", "")),
                            str(payload.get("created_at", "")),
                            str(payload.get("updated_at", "")),
                            self._idempotency_key(payload),
                        ),
                    )
            except (OSError, json.JSONDecodeError, sqlite3.Error):
                logger.warning("Could not import legacy job manifest %s", manifest_path)

    @contextmanager
    def _write_transaction(self) -> Iterator[sqlite3.Connection]:
        connection = self._connect()
        try:
            connection.execute("BEGIN IMMEDIATE")
            yield connection
            connection.commit()
        except Exception:
            connection.rollback()
            raise
        finally:
            connection.close()

    def _connect(self) -> sqlite3.Connection:
        connection = sqlite3.connect(
            self.database_path,
            timeout=5.0,
            isolation_level=None,
        )
        connection.execute("PRAGMA busy_timeout = 5000")
        return connection

    def _expires_at(self) -> str:
        return (datetime.now(UTC) + timedelta(seconds=self.lease_duration_seconds)).isoformat()

    def _now(self) -> str:
        return datetime.now(UTC).isoformat()

    def _idempotency_key(self, payload: dict[str, Any]) -> str | None:
        value = payload.get("idempotency_key")
        return str(value) if value else None

    def _serialize(self, payload: dict[str, Any]) -> str:
        return json.dumps(payload, separators=(",", ":"), sort_keys=True)

    def _deserialize(self, payload: str) -> dict[str, Any]:
        value = json.loads(payload)
        if not isinstance(value, dict):
            raise ValueError("Persisted job payload must be an object")
        return value

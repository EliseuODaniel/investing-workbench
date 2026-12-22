use chrono::{DateTime, Duration, Utc};
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::Database;
use crate::error::{DataError, DataResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRecord {
    pub job_id: String,
    pub idempotency_key: String,
    pub job_kind: String,
    pub status: String,
    pub progress_pct: f64,
    pub request_json: String,
    pub run_id: Option<String>,
    pub error_message: Option<String>,
    pub events_json: String,
    pub lease_owner: Option<String>,
    pub lease_expires_at: Option<String>,
    pub fencing_token: i64,
    pub heartbeat_at: Option<String>,
    pub cancel_requested: bool,
    pub attempts: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PairsJobRecord {
    pub job_id: String,
    pub idempotency_key: Option<String>,
    pub leg_a: String,
    pub leg_b: String,
    pub status: String,
    pub progress_pct: f64,
    pub request_json: String,
    pub result_json: Option<String>,
    pub error_message: Option<String>,
    pub lease_owner: Option<String>,
    pub lease_expires_at: Option<String>,
    pub fencing_token: i64,
    pub heartbeat_at: Option<String>,
    pub cancel_requested: bool,
    pub attempts: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnqueueResult<T> {
    pub record: T,
    pub created: bool,
}

#[derive(Clone)]
pub struct JobRepository {
    db: Database,
}

impl JobRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    /// Idempotently enqueue a job. If `idempotency_key` already exists, returns the existing job.
    pub fn enqueue(
        &self,
        idempotency_key: &str,
        job_kind: &str,
        request_json: &str,
        now: DateTime<Utc>,
    ) -> DataResult<EnqueueResult<JobRecord>> {
        self.db.with_immediate_tx(|tx| {
            if let Some(existing) = tx
                .query_row(
                    "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                            request_json, run_id, error_message, events_json,
                            lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                            cancel_requested, attempts, created_at, updated_at
                     FROM jobs WHERE idempotency_key = ?1",
                    [idempotency_key],
                    row_to_job,
                )
                .optional()?
            {
                return Ok(EnqueueResult {
                    record: existing,
                    created: false,
                });
            }

            let job_id = Uuid::new_v4().to_string();
            let ts = now.to_rfc3339();
            tx.execute(
                "INSERT INTO jobs (
                    job_id, idempotency_key, job_kind, status, progress_pct,
                    request_json, events_json, fencing_token, cancel_requested,
                    attempts, created_at, updated_at
                ) VALUES (?1, ?2, ?3, 'queued', 0.0, ?4, '[]', 0, 0, 0, ?5, ?5)",
                (&job_id, idempotency_key, job_kind, request_json, &ts),
            )?;

            let rec = tx.query_row(
                "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                        request_json, run_id, error_message, events_json,
                        lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                        cancel_requested, attempts, created_at, updated_at
                 FROM jobs WHERE job_id = ?1",
                [&job_id],
                row_to_job,
            )?;

            Ok(EnqueueResult {
                record: rec,
                created: true,
            })
        })
    }

    /// Atomically claim the oldest queued job, advancing its fencing token and lease.
    pub fn claim_next(
        &self,
        worker_id: &str,
        lease_seconds: i64,
        now: DateTime<Utc>,
    ) -> DataResult<Option<JobRecord>> {
        let lease_until = (now + Duration::seconds(lease_seconds.max(1))).to_rfc3339();
        let now_s = now.to_rfc3339();

        self.db.with_immediate_tx(|tx| {
            let next_id: Option<String> = tx
                .query_row(
                    "SELECT job_id FROM jobs
                     WHERE status = 'queued' AND cancel_requested = 0
                     ORDER BY created_at ASC, rowid ASC
                     LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()?;

            let Some(job_id) = next_id else {
                return Ok(None);
            };

            let updated = tx.execute(
                "UPDATE jobs
                 SET status = 'running',
                     lease_owner = ?2,
                     lease_expires_at = ?3,
                     heartbeat_at = ?4,
                     fencing_token = fencing_token + 1,
                     attempts = attempts + 1,
                     updated_at = ?4
                 WHERE job_id = ?1 AND status = 'queued'",
                (&job_id, worker_id, &lease_until, &now_s),
            )?;

            if updated == 0 {
                return Ok(None);
            }

            let rec = tx.query_row(
                "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                        request_json, run_id, error_message, events_json,
                        lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                        cancel_requested, attempts, created_at, updated_at
                 FROM jobs WHERE job_id = ?1",
                [&job_id],
                row_to_job,
            )?;
            Ok(Some(rec))
        })
    }

    /// Extend a running job's lease and optionally update progress/events. Fails if fenced out.
    #[allow(clippy::too_many_arguments)]
    pub fn heartbeat(
        &self,
        job_id: &str,
        worker_id: &str,
        fencing_token: i64,
        lease_seconds: i64,
        progress_pct: Option<f64>,
        event_message: Option<&str>,
        now: DateTime<Utc>,
    ) -> DataResult<JobRecord> {
        let lease_until = (now + Duration::seconds(lease_seconds.max(1))).to_rfc3339();
        let now_s = now.to_rfc3339();

        self.db.with_immediate_tx(|tx| {
            let current: Option<JobRecord> = tx
                .query_row(
                    "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                            request_json, run_id, error_message, events_json,
                            lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                            cancel_requested, attempts, created_at, updated_at
                     FROM jobs WHERE job_id = ?1",
                    [job_id],
                    row_to_job,
                )
                .optional()?;

            let Some(current) = current else {
                return Err(DataError::NotFound(format!("job {job_id} not found")));
            };

            if current.status != "running"
                || current.lease_owner.as_deref() != Some(worker_id)
                || current.fencing_token != fencing_token
            {
                return Err(DataError::Conflict(format!(
                    "stale lease or fencing token for job {job_id}"
                )));
            }

            let new_progress = progress_pct
                .map(|p| p.clamp(0.0, 100.0))
                .unwrap_or(current.progress_pct);

            let new_events = if let Some(msg) = event_message {
                append_event_json(&current.events_json, &now_s, msg)
            } else {
                current.events_json
            };

            let changed = tx.execute(
                "UPDATE jobs
                 SET lease_expires_at = ?2,
                     heartbeat_at = ?3,
                     progress_pct = ?4,
                     events_json = ?5,
                     updated_at = ?3
                 WHERE job_id = ?1
                   AND status = 'running'
                   AND lease_owner = ?6
                   AND fencing_token = ?7",
                (
                    job_id,
                    &lease_until,
                    &now_s,
                    new_progress,
                    &new_events,
                    worker_id,
                    fencing_token,
                ),
            )?;

            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "fencing token mismatch during heartbeat for job {job_id}"
                )));
            }

            let rec = tx.query_row(
                "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                        request_json, run_id, error_message, events_json,
                        lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                        cancel_requested, attempts, created_at, updated_at
                 FROM jobs WHERE job_id = ?1",
                [job_id],
                row_to_job,
            )?;
            Ok(rec)
        })
    }

    /// Mark a job completed; fenced by `fencing_token`.
    pub fn complete(
        &self,
        job_id: &str,
        fencing_token: i64,
        run_id: Option<&str>,
        now: DateTime<Utc>,
    ) -> DataResult<()> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE jobs
                 SET status = 'completed',
                     progress_pct = 100.0,
                     run_id = COALESCE(?2, run_id),
                     lease_owner = NULL,
                     lease_expires_at = NULL,
                     updated_at = ?3
                 WHERE job_id = ?1 AND status = 'running' AND fencing_token = ?4",
                (job_id, run_id, &now_s, fencing_token),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "cannot complete job {job_id}: stale fencing token {fencing_token} or not running"
                )));
            }
            Ok(())
        })
    }

    /// Mark a job failed; fenced by `fencing_token`.
    pub fn fail(
        &self,
        job_id: &str,
        fencing_token: i64,
        error_message: &str,
        now: DateTime<Utc>,
    ) -> DataResult<()> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE jobs
                 SET status = 'failed',
                     error_message = ?2,
                     lease_owner = NULL,
                     lease_expires_at = NULL,
                     updated_at = ?3
                 WHERE job_id = ?1 AND status = 'running' AND fencing_token = ?4",
                (job_id, error_message, &now_s, fencing_token),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "cannot fail job {job_id}: stale fencing token {fencing_token} or not running"
                )));
            }
            Ok(())
        })
    }

    /// Request cancellation: queued jobs cancel immediately; running jobs get `cancel_requested=1`.
    pub fn cancel(&self, job_id: &str, now: DateTime<Utc>) -> DataResult<JobRecord> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let rec: Option<JobRecord> = tx
                .query_row(
                    "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                            request_json, run_id, error_message, events_json,
                            lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                            cancel_requested, attempts, created_at, updated_at
                     FROM jobs WHERE job_id = ?1",
                    [job_id],
                    row_to_job,
                )
                .optional()?;

            let Some(rec) = rec else {
                return Err(DataError::NotFound(format!("job {job_id} not found")));
            };

            match rec.status.as_str() {
                "queued" => {
                    tx.execute(
                        "UPDATE jobs
                         SET status = 'cancelled', cancel_requested = 1, updated_at = ?2
                         WHERE job_id = ?1",
                        (job_id, &now_s),
                    )?;
                }
                "running" => {
                    tx.execute(
                        "UPDATE jobs
                         SET cancel_requested = 1, updated_at = ?2
                         WHERE job_id = ?1",
                        (job_id, &now_s),
                    )?;
                }
                _ => {}
            }

            let updated = tx.query_row(
                "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                        request_json, run_id, error_message, events_json,
                        lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                        cancel_requested, attempts, created_at, updated_at
                 FROM jobs WHERE job_id = ?1",
                [job_id],
                row_to_job,
            )?;
            Ok(updated)
        })
    }

    /// Resume a failed or cancelled job by putting it back into `queued`.
    pub fn resume(&self, job_id: &str, now: DateTime<Utc>) -> DataResult<JobRecord> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE jobs
                 SET status = 'queued',
                     cancel_requested = 0,
                     error_message = NULL,
                     lease_owner = NULL,
                     lease_expires_at = NULL,
                     updated_at = ?2
                 WHERE job_id = ?1 AND status IN ('failed', 'cancelled')",
                (job_id, &now_s),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "job {job_id} cannot be resumed from its current state"
                )));
            }
            let updated = tx.query_row(
                "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                        request_json, run_id, error_message, events_json,
                        lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                        cancel_requested, attempts, created_at, updated_at
                 FROM jobs WHERE job_id = ?1",
                [job_id],
                row_to_job,
            )?;
            Ok(updated)
        })
    }

    /// Recover all running jobs whose lease expired at or before `now`.
    pub fn recover_expired_leases(&self, now: DateTime<Utc>) -> DataResult<Vec<String>> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let mut stmt = tx.prepare(
                "SELECT job_id FROM jobs
                 WHERE status = 'running'
                   AND lease_expires_at IS NOT NULL
                   AND lease_expires_at <= ?1",
            )?;
            let expired_ids: Vec<String> = stmt
                .query_map([&now_s], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            for id in &expired_ids {
                tx.execute(
                    "UPDATE jobs
                     SET status = CASE WHEN cancel_requested = 1 THEN 'cancelled' ELSE 'queued' END,
                         lease_owner = NULL,
                         lease_expires_at = NULL,
                         updated_at = ?2
                     WHERE job_id = ?1 AND status = 'running'",
                    (id, &now_s),
                )?;
            }
            Ok(expired_ids)
        })
    }

    pub fn get(&self, job_id: &str) -> DataResult<Option<JobRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                            request_json, run_id, error_message, events_json,
                            lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                            cancel_requested, attempts, created_at, updated_at
                     FROM jobs WHERE job_id = ?1",
                    [job_id],
                    row_to_job,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list(&self, status_filter: Option<&str>, limit: u32) -> DataResult<Vec<JobRecord>> {
        self.db.with_conn(|conn| {
            if let Some(status) = status_filter {
                let mut stmt = conn.prepare(
                    "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                            request_json, run_id, error_message, events_json,
                            lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                            cancel_requested, attempts, created_at, updated_at
                     FROM jobs WHERE status = ?1
                     ORDER BY updated_at DESC LIMIT ?2",
                )?;
                let rows = stmt
                    .query_map((status, limit), row_to_job)?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            } else {
                let mut stmt = conn.prepare(
                    "SELECT job_id, idempotency_key, job_kind, status, progress_pct,
                            request_json, run_id, error_message, events_json,
                            lease_owner, lease_expires_at, fencing_token, heartbeat_at,
                            cancel_requested, attempts, created_at, updated_at
                     FROM jobs
                     ORDER BY updated_at DESC LIMIT ?1",
                )?;
                let rows = stmt
                    .query_map([limit], row_to_job)?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            }
        })
    }
}

#[derive(Clone)]
pub struct PairsJobRepository {
    db: Database,
}

impl PairsJobRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn enqueue(
        &self,
        idempotency_key: &str,
        leg_a: &str,
        leg_b: &str,
        request_json: &str,
        now: DateTime<Utc>,
    ) -> DataResult<EnqueueResult<PairsJobRecord>> {
        self.db.with_immediate_tx(|tx| {
            if let Some(existing) = tx
                .query_row(
                    "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                            request_json, result_json, error_message, lease_owner,
                            lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                            attempts, created_at, updated_at
                     FROM pairs_jobs WHERE idempotency_key = ?1",
                    [idempotency_key],
                    row_to_pairs_job,
                )
                .optional()?
            {
                return Ok(EnqueueResult {
                    record: existing,
                    created: false,
                });
            }

            let job_id = Uuid::new_v4().to_string();
            let ts = now.to_rfc3339();
            tx.execute(
                "INSERT INTO pairs_jobs (
                    job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                    request_json, fencing_token, cancel_requested, attempts,
                    created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, 'queued', 0.0, ?5, 0, 0, 0, ?6, ?6)",
                (&job_id, idempotency_key, leg_a, leg_b, request_json, &ts),
            )?;

            let rec = tx.query_row(
                "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                        request_json, result_json, error_message, lease_owner,
                        lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                        attempts, created_at, updated_at
                 FROM pairs_jobs WHERE job_id = ?1",
                [&job_id],
                row_to_pairs_job,
            )?;

            Ok(EnqueueResult {
                record: rec,
                created: true,
            })
        })
    }

    pub fn claim_next(
        &self,
        worker_id: &str,
        lease_seconds: i64,
        now: DateTime<Utc>,
    ) -> DataResult<Option<PairsJobRecord>> {
        let lease_until = (now + Duration::seconds(lease_seconds.max(1))).to_rfc3339();
        let now_s = now.to_rfc3339();

        self.db.with_immediate_tx(|tx| {
            let next_id: Option<String> = tx
                .query_row(
                    "SELECT job_id FROM pairs_jobs
                     WHERE status = 'queued' AND cancel_requested = 0
                     ORDER BY created_at ASC, rowid ASC
                     LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .optional()?;

            let Some(job_id) = next_id else {
                return Ok(None);
            };

            let updated = tx.execute(
                "UPDATE pairs_jobs
                 SET status = 'running',
                     lease_owner = ?2,
                     lease_expires_at = ?3,
                     heartbeat_at = ?4,
                     fencing_token = fencing_token + 1,
                     attempts = attempts + 1,
                     updated_at = ?4
                 WHERE job_id = ?1 AND status = 'queued'",
                (&job_id, worker_id, &lease_until, &now_s),
            )?;
            if updated == 0 {
                return Ok(None);
            }

            let rec = tx.query_row(
                "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                        request_json, result_json, error_message, lease_owner,
                        lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                        attempts, created_at, updated_at
                 FROM pairs_jobs WHERE job_id = ?1",
                [&job_id],
                row_to_pairs_job,
            )?;
            Ok(Some(rec))
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn heartbeat(
        &self,
        job_id: &str,
        worker_id: &str,
        fencing_token: i64,
        lease_seconds: i64,
        progress_pct: Option<f64>,
        now: DateTime<Utc>,
    ) -> DataResult<PairsJobRecord> {
        let lease_until = (now + Duration::seconds(lease_seconds.max(1))).to_rfc3339();
        let now_s = now.to_rfc3339();

        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE pairs_jobs
                 SET lease_expires_at = ?2,
                     heartbeat_at = ?3,
                     progress_pct = COALESCE(?4, progress_pct),
                     updated_at = ?3
                 WHERE job_id = ?1
                   AND status = 'running'
                   AND lease_owner = ?5
                   AND fencing_token = ?6",
                (
                    job_id,
                    &lease_until,
                    &now_s,
                    progress_pct.map(|p| p.clamp(0.0, 100.0)),
                    worker_id,
                    fencing_token,
                ),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "stale lease or fencing token for pairs job {job_id}"
                )));
            }
            let rec = tx.query_row(
                "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                        request_json, result_json, error_message, lease_owner,
                        lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                        attempts, created_at, updated_at
                 FROM pairs_jobs WHERE job_id = ?1",
                [job_id],
                row_to_pairs_job,
            )?;
            Ok(rec)
        })
    }

    pub fn complete(
        &self,
        job_id: &str,
        fencing_token: i64,
        result_json: &str,
        now: DateTime<Utc>,
    ) -> DataResult<()> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE pairs_jobs
                 SET status = 'completed',
                     progress_pct = 100.0,
                     result_json = ?2,
                     lease_owner = NULL,
                     lease_expires_at = NULL,
                     updated_at = ?3
                 WHERE job_id = ?1 AND status = 'running' AND fencing_token = ?4",
                (job_id, result_json, &now_s, fencing_token),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "stale fencing token {fencing_token} for pairs job {job_id}"
                )));
            }
            Ok(())
        })
    }

    pub fn fail(
        &self,
        job_id: &str,
        fencing_token: i64,
        error_message: &str,
        now: DateTime<Utc>,
    ) -> DataResult<()> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE pairs_jobs
                 SET status = 'failed',
                     error_message = ?2,
                     lease_owner = NULL,
                     lease_expires_at = NULL,
                     updated_at = ?3
                 WHERE job_id = ?1 AND status = 'running' AND fencing_token = ?4",
                (job_id, error_message, &now_s, fencing_token),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "stale fencing token {fencing_token} for pairs job {job_id}"
                )));
            }
            Ok(())
        })
    }

    pub fn cancel(&self, job_id: &str, now: DateTime<Utc>) -> DataResult<PairsJobRecord> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let rec: Option<PairsJobRecord> = tx
                .query_row(
                    "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                            request_json, result_json, error_message, lease_owner,
                            lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                            attempts, created_at, updated_at
                     FROM pairs_jobs WHERE job_id = ?1",
                    [job_id],
                    row_to_pairs_job,
                )
                .optional()?;

            let Some(rec) = rec else {
                return Err(DataError::NotFound(format!("pairs job {job_id} not found")));
            };

            if rec.status == "queued" {
                tx.execute(
                    "UPDATE pairs_jobs SET status = 'cancelled', cancel_requested = 1, updated_at = ?2 WHERE job_id = ?1",
                    (job_id, &now_s),
                )?;
            } else if rec.status == "running" {
                tx.execute(
                    "UPDATE pairs_jobs SET cancel_requested = 1, updated_at = ?2 WHERE job_id = ?1",
                    (job_id, &now_s),
                )?;
            }

            let updated = tx.query_row(
                "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                        request_json, result_json, error_message, lease_owner,
                        lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                        attempts, created_at, updated_at
                 FROM pairs_jobs WHERE job_id = ?1",
                [job_id],
                row_to_pairs_job,
            )?;
            Ok(updated)
        })
    }

    pub fn resume(&self, job_id: &str, now: DateTime<Utc>) -> DataResult<PairsJobRecord> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let changed = tx.execute(
                "UPDATE pairs_jobs
                 SET status = 'queued',
                     cancel_requested = 0,
                     error_message = NULL,
                     lease_owner = NULL,
                     lease_expires_at = NULL,
                     updated_at = ?2
                 WHERE job_id = ?1 AND status IN ('failed', 'cancelled')",
                (job_id, &now_s),
            )?;
            if changed == 0 {
                return Err(DataError::Conflict(format!(
                    "pairs job {job_id} cannot be resumed from current state"
                )));
            }
            let updated = tx.query_row(
                "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                        request_json, result_json, error_message, lease_owner,
                        lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                        attempts, created_at, updated_at
                 FROM pairs_jobs WHERE job_id = ?1",
                [job_id],
                row_to_pairs_job,
            )?;
            Ok(updated)
        })
    }

    pub fn recover_expired_leases(&self, now: DateTime<Utc>) -> DataResult<Vec<String>> {
        let now_s = now.to_rfc3339();
        self.db.with_immediate_tx(|tx| {
            let mut stmt = tx.prepare(
                "SELECT job_id FROM pairs_jobs
                 WHERE status = 'running'
                   AND lease_expires_at IS NOT NULL
                   AND lease_expires_at <= ?1",
            )?;
            let ids: Vec<String> = stmt
                .query_map([&now_s], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?;
            drop(stmt);

            for id in &ids {
                tx.execute(
                    "UPDATE pairs_jobs
                     SET status = CASE WHEN cancel_requested = 1 THEN 'cancelled' ELSE 'queued' END,
                         lease_owner = NULL,
                         lease_expires_at = NULL,
                         updated_at = ?2
                     WHERE job_id = ?1 AND status = 'running'",
                    (id, &now_s),
                )?;
            }
            Ok(ids)
        })
    }

    pub fn get(&self, job_id: &str) -> DataResult<Option<PairsJobRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT job_id, idempotency_key, leg_a, leg_b, status, progress_pct,
                            request_json, result_json, error_message, lease_owner,
                            lease_expires_at, fencing_token, heartbeat_at, cancel_requested,
                            attempts, created_at, updated_at
                     FROM pairs_jobs WHERE job_id = ?1",
                    [job_id],
                    row_to_pairs_job,
                )
                .optional()?;
            Ok(rec)
        })
    }
}

fn append_event_json(existing_json: &str, ts: &str, message: &str) -> String {
    let mut events: Vec<serde_json::Value> =
        serde_json::from_str(existing_json).unwrap_or_default();
    events.push(serde_json::json!({ "ts": ts, "message": message }));
    serde_json::to_string(&events).unwrap_or_else(|_| "[]".to_string())
}

fn row_to_job(row: &Row<'_>) -> rusqlite::Result<JobRecord> {
    Ok(JobRecord {
        job_id: row.get(0)?,
        idempotency_key: row.get(1)?,
        job_kind: row.get(2)?,
        status: row.get(3)?,
        progress_pct: row.get(4)?,
        request_json: row.get(5)?,
        run_id: row.get(6)?,
        error_message: row.get(7)?,
        events_json: row.get(8)?,
        lease_owner: row.get(9)?,
        lease_expires_at: row.get(10)?,
        fencing_token: row.get(11)?,
        heartbeat_at: row.get(12)?,
        cancel_requested: row.get::<_, i64>(13)? != 0,
        attempts: row.get(14)?,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
    })
}

fn row_to_pairs_job(row: &Row<'_>) -> rusqlite::Result<PairsJobRecord> {
    Ok(PairsJobRecord {
        job_id: row.get(0)?,
        idempotency_key: row.get(1)?,
        leg_a: row.get(2)?,
        leg_b: row.get(3)?,
        status: row.get(4)?,
        progress_pct: row.get(5)?,
        request_json: row.get(6)?,
        result_json: row.get(7)?,
        error_message: row.get(8)?,
        lease_owner: row.get(9)?,
        lease_expires_at: row.get(10)?,
        fencing_token: row.get(11)?,
        heartbeat_at: row.get(12)?,
        cancel_requested: row.get::<_, i64>(13)? != 0,
        attempts: row.get(14)?,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
    })
}

use chrono::{DateTime, Utc};
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::DataResult;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub run_id: String,
    pub config_path: String,
    pub strategy_name: String,
    pub status: String,
    pub metrics_json: String,
    pub manifest_json: String,
    pub result_json: String,
    pub artifact_sha256: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct RunRepository {
    db: Database,
}

impl RunRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn upsert(&self, run: &RunRecord) -> DataResult<()> {
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO runs (
                    run_id, config_path, strategy_name, status,
                    metrics_json, manifest_json, result_json,
                    artifact_sha256, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                ON CONFLICT(run_id) DO UPDATE SET
                    config_path = excluded.config_path,
                    strategy_name = excluded.strategy_name,
                    status = excluded.status,
                    metrics_json = excluded.metrics_json,
                    manifest_json = excluded.manifest_json,
                    result_json = excluded.result_json,
                    artifact_sha256 = excluded.artifact_sha256,
                    updated_at = excluded.updated_at",
                (
                    &run.run_id,
                    &run.config_path,
                    &run.strategy_name,
                    &run.status,
                    &run.metrics_json,
                    &run.manifest_json,
                    &run.result_json,
                    &run.artifact_sha256,
                    &run.created_at,
                    &run.updated_at,
                ),
            )?;
            Ok(())
        })
    }

    pub fn get(&self, run_id: &str) -> DataResult<Option<RunRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT run_id, config_path, strategy_name, status,
                            metrics_json, manifest_json, result_json,
                            artifact_sha256, created_at, updated_at
                     FROM runs WHERE run_id = ?1",
                    [run_id],
                    row_to_run,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list(&self, limit: u32, offset: u32) -> DataResult<Vec<RunRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT run_id, config_path, strategy_name, status,
                        metrics_json, manifest_json, result_json,
                        artifact_sha256, created_at, updated_at
                 FROM runs
                 ORDER BY created_at DESC
                 LIMIT ?1 OFFSET ?2",
            )?;
            let rows = stmt
                .query_map((limit, offset), row_to_run)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn update_status(
        &self,
        run_id: &str,
        status: &str,
        artifact_sha256: Option<&str>,
        now: DateTime<Utc>,
    ) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE runs
                 SET status = ?2,
                     artifact_sha256 = COALESCE(?3, artifact_sha256),
                     updated_at = ?4
                 WHERE run_id = ?1",
                (run_id, status, artifact_sha256, now.to_rfc3339()),
            )?;
            Ok(changed > 0)
        })
    }

    pub fn delete(&self, run_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute("DELETE FROM runs WHERE run_id = ?1", [run_id])?;
            Ok(changed > 0)
        })
    }
}

fn row_to_run(row: &Row<'_>) -> rusqlite::Result<RunRecord> {
    Ok(RunRecord {
        run_id: row.get(0)?,
        config_path: row.get(1)?,
        strategy_name: row.get(2)?,
        status: row.get(3)?,
        metrics_json: row.get(4)?,
        manifest_json: row.get(5)?,
        result_json: row.get(6)?,
        artifact_sha256: row.get(7)?,
        created_at: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

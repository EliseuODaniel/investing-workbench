use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use rusqlite::{OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::DataResult;
use crate::hash::sha256_file;
use crate::parquet_io::{
    inspect_parquet_metadata, read_ohlcv_csv, read_ohlcv_parquet, write_ohlcv_parquet,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetRefreshPolicy {
    pub enabled: bool,
    pub cadence_hours: i64,
    pub max_stale_sessions: u32,
}

impl Default for DatasetRefreshPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            cadence_hours: 24,
            max_stale_sessions: 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DatasetRecord {
    pub dataset_id: String,
    pub display_name: String,
    pub provider: String,
    pub asset_class: String,
    pub file_path: String,
    pub sha256: String,
    pub row_count: i64,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub metadata_json: String,
    pub validation_json: String,
    pub refresh_policy_json: String,
    pub provenance_json: String,
    pub last_refreshed_at: Option<String>,
    pub next_refresh_due_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct DatasetRepository {
    db: Database,
}

impl DatasetRepository {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn upsert(&self, record: &DatasetRecord) -> DataResult<()> {
        let normalized_path = to_posix_path(&record.file_path);
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO datasets (
                    dataset_id, display_name, provider, asset_class, file_path, sha256,
                    row_count, start_date, end_date, metadata_json, validation_json,
                    refresh_policy_json, provenance_json, last_refreshed_at,
                    next_refresh_due_at, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
                ON CONFLICT(dataset_id) DO UPDATE SET
                    display_name = excluded.display_name,
                    provider = excluded.provider,
                    asset_class = excluded.asset_class,
                    file_path = excluded.file_path,
                    sha256 = excluded.sha256,
                    row_count = excluded.row_count,
                    start_date = excluded.start_date,
                    end_date = excluded.end_date,
                    metadata_json = excluded.metadata_json,
                    validation_json = excluded.validation_json,
                    refresh_policy_json = excluded.refresh_policy_json,
                    provenance_json = excluded.provenance_json,
                    last_refreshed_at = excluded.last_refreshed_at,
                    next_refresh_due_at = excluded.next_refresh_due_at,
                    updated_at = excluded.updated_at",
                rusqlite::params![
                    &record.dataset_id,
                    &record.display_name,
                    &record.provider,
                    &record.asset_class,
                    &normalized_path,
                    &record.sha256,
                    record.row_count,
                    &record.start_date,
                    &record.end_date,
                    &record.metadata_json,
                    &record.validation_json,
                    &record.refresh_policy_json,
                    &record.provenance_json,
                    &record.last_refreshed_at,
                    &record.next_refresh_due_at,
                    &record.created_at,
                    &record.updated_at,
                ],
            )?;
            Ok(())
        })
    }

    pub fn get(&self, dataset_id: &str) -> DataResult<Option<DatasetRecord>> {
        self.db.with_conn(|conn| {
            let rec = conn
                .query_row(
                    "SELECT dataset_id, display_name, provider, asset_class, file_path, sha256,
                            row_count, start_date, end_date, metadata_json, validation_json,
                            refresh_policy_json, provenance_json, last_refreshed_at,
                            next_refresh_due_at, created_at, updated_at
                     FROM datasets WHERE dataset_id = ?1",
                    [dataset_id],
                    row_to_dataset,
                )
                .optional()?;
            Ok(rec)
        })
    }

    pub fn list(&self) -> DataResult<Vec<DatasetRecord>> {
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT dataset_id, display_name, provider, asset_class, file_path, sha256,
                        row_count, start_date, end_date, metadata_json, validation_json,
                        refresh_policy_json, provenance_json, last_refreshed_at,
                        next_refresh_due_at, created_at, updated_at
                 FROM datasets ORDER BY dataset_id ASC",
            )?;
            let rows = stmt
                .query_map([], row_to_dataset)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn list_due_for_refresh(&self, now: DateTime<Utc>) -> DataResult<Vec<DatasetRecord>> {
        let now_s = now.to_rfc3339();
        self.db.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT dataset_id, display_name, provider, asset_class, file_path, sha256,
                        row_count, start_date, end_date, metadata_json, validation_json,
                        refresh_policy_json, provenance_json, last_refreshed_at,
                        next_refresh_due_at, created_at, updated_at
                 FROM datasets
                 WHERE next_refresh_due_at IS NOT NULL AND next_refresh_due_at <= ?1
                 ORDER BY next_refresh_due_at ASC",
            )?;
            let rows = stmt
                .query_map([&now_s], row_to_dataset)?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
    }

    pub fn set_refresh_policy(
        &self,
        dataset_id: &str,
        policy: &DatasetRefreshPolicy,
        now: DateTime<Utc>,
    ) -> DataResult<bool> {
        let policy_json = serde_json::to_string(policy)?;
        let next_due = if policy.enabled {
            Some((now + Duration::hours(policy.cadence_hours.max(1))).to_rfc3339())
        } else {
            None
        };
        let now_s = now.to_rfc3339();
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE datasets
                 SET refresh_policy_json = ?2,
                     next_refresh_due_at = ?3,
                     updated_at = ?4
                 WHERE dataset_id = ?1",
                (dataset_id, &policy_json, &next_due, &now_s),
            )?;
            Ok(changed > 0)
        })
    }

    pub fn delete(&self, dataset_id: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute("DELETE FROM datasets WHERE dataset_id = ?1", [dataset_id])?;
            Ok(changed > 0)
        })
    }

    /// Discover all `.parquet` and `.csv` files under `data_dir`, storing POSIX relative paths
    /// relative to `workspace_root`.
    pub fn discover_directory(
        &self,
        workspace_root: impl AsRef<Path>,
        data_dir: impl AsRef<Path>,
        now: DateTime<Utc>,
    ) -> DataResult<Vec<DatasetRecord>> {
        let root = workspace_root.as_ref();
        let dir = data_dir.as_ref();
        if !dir.is_dir() {
            return Ok(Vec::new());
        }

        let mut discovered = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            if !matches!(ext.as_deref(), Some("parquet") | Some("csv")) {
                continue;
            }

            let rel = path.strip_prefix(root).unwrap_or(&path);
            let rel_posix = to_posix_path(&rel.to_string_lossy());
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("dataset")
                .to_string();
            let sha = sha256_file(&path)?;

            let (row_count, start_date, end_date) = match ext.as_deref() {
                Some("parquet") => {
                    let meta = inspect_parquet_metadata(&path)?;
                    let (start, end) = match read_ohlcv_parquet(&path) {
                        Ok(rows) if !rows.is_empty() => {
                            let s = DateTime::from_timestamp_millis(rows[0].timestamp_ms)
                                .map(|dt| dt.format("%Y-%m-%d").to_string());
                            let e = DateTime::from_timestamp_millis(
                                rows[rows.len() - 1].timestamp_ms,
                            )
                            .map(|dt| dt.format("%Y-%m-%d").to_string());
                            (s, e)
                        }
                        _ => (None, None),
                    };
                    (meta.num_rows, start, end)
                }
                Some("csv") => {
                    let rows = read_ohlcv_csv(&path).unwrap_or_default();
                    let start = rows
                        .first()
                        .and_then(|r| DateTime::from_timestamp_millis(r.timestamp_ms))
                        .map(|dt| dt.format("%Y-%m-%d").to_string());
                    let end = rows
                        .last()
                        .and_then(|r| DateTime::from_timestamp_millis(r.timestamp_ms))
                        .map(|dt| dt.format("%Y-%m-%d").to_string());
                    (rows.len() as i64, start, end)
                }
                _ => (0, None, None),
            };

            let ts = now.to_rfc3339();
            let policy = DatasetRefreshPolicy::default();
            let rec = DatasetRecord {
                dataset_id: stem.clone(),
                display_name: stem.replace('_', " "),
                provider: "local_catalog".to_string(),
                asset_class: infer_asset_class(&stem).to_string(),
                file_path: rel_posix,
                sha256: sha,
                row_count,
                start_date,
                end_date,
                metadata_json: serde_json::json!({ "format": ext.unwrap_or_default() }).to_string(),
                validation_json: serde_json::json!({ "status": "ok" }).to_string(),
                refresh_policy_json: serde_json::to_string(&policy)?,
                provenance_json: serde_json::json!({
                    "discovered_at": &ts,
                    "source": "filesystem_scan"
                })
                .to_string(),
                last_refreshed_at: Some(ts.clone()),
                next_refresh_due_at: Some(
                    (now + Duration::hours(policy.cadence_hours)).to_rfc3339(),
                ),
                created_at: ts.clone(),
                updated_at: ts,
            };

            self.upsert(&rec)?;
            discovered.push(rec);
        }

        discovered.sort_by(|a, b| a.dataset_id.cmp(&b.dataset_id));
        Ok(discovered)
    }

    /// Import an OHLCV CSV file into canonical Parquet and register it in `datasets`.
    #[allow(clippy::too_many_arguments)]
    pub fn import_csv_to_parquet(
        &self,
        workspace_root: impl AsRef<Path>,
        csv_path: impl AsRef<Path>,
        dest_parquet_path: impl AsRef<Path>,
        dataset_id: &str,
        provider: &str,
        asset_class: &str,
        now: DateTime<Utc>,
    ) -> DataResult<DatasetRecord> {
        let rows = read_ohlcv_csv(&csv_path)?;
        write_ohlcv_parquet(&dest_parquet_path, &rows)?;
        let sha = sha256_file(&dest_parquet_path)?;
        let rel = dest_parquet_path
            .as_ref()
            .strip_prefix(workspace_root.as_ref())
            .unwrap_or(dest_parquet_path.as_ref());
        let rel_posix = to_posix_path(&rel.to_string_lossy());

        let start = rows
            .first()
            .and_then(|r| DateTime::from_timestamp_millis(r.timestamp_ms))
            .map(|dt| dt.format("%Y-%m-%d").to_string());
        let end = rows
            .last()
            .and_then(|r| DateTime::from_timestamp_millis(r.timestamp_ms))
            .map(|dt| dt.format("%Y-%m-%d").to_string());

        let ts = now.to_rfc3339();
        let policy = DatasetRefreshPolicy::default();
        let rec = DatasetRecord {
            dataset_id: dataset_id.to_string(),
            display_name: dataset_id.replace('_', " "),
            provider: provider.to_string(),
            asset_class: asset_class.to_string(),
            file_path: rel_posix,
            sha256: sha,
            row_count: rows.len() as i64,
            start_date: start,
            end_date: end,
            metadata_json: serde_json::json!({ "format": "parquet", "imported_from": "csv" })
                .to_string(),
            validation_json: serde_json::json!({ "status": "ok" }).to_string(),
            refresh_policy_json: serde_json::to_string(&policy)?,
            provenance_json: serde_json::json!({
                "imported_at": &ts,
                "source_csv": to_posix_path(&csv_path.as_ref().to_string_lossy())
            })
            .to_string(),
            last_refreshed_at: Some(ts.clone()),
            next_refresh_due_at: Some((now + Duration::hours(policy.cadence_hours)).to_rfc3339()),
            created_at: ts.clone(),
            updated_at: ts,
        };
        self.upsert(&rec)?;
        Ok(rec)
    }
}

pub fn to_posix_path(path: &str) -> String {
    path.replace('\\', "/")
}

fn infer_asset_class(stem: &str) -> &'static str {
    let lower = stem.to_ascii_lowercase();
    if lower.contains("btc") || lower.contains("eth") {
        "crypto"
    } else if lower.contains("selic") || lower.contains("ipca") || lower.contains("tesouro") {
        "fixed_income"
    } else if lower.contains("bova") || lower.contains("ivvb") || lower.contains("benchmark") {
        "etf_index"
    } else {
        "equity"
    }
}

fn row_to_dataset(row: &Row<'_>) -> rusqlite::Result<DatasetRecord> {
    Ok(DatasetRecord {
        dataset_id: row.get(0)?,
        display_name: row.get(1)?,
        provider: row.get(2)?,
        asset_class: row.get(3)?,
        file_path: row.get(4)?,
        sha256: row.get(5)?,
        row_count: row.get(6)?,
        start_date: row.get(7)?,
        end_date: row.get(8)?,
        metadata_json: row.get(9)?,
        validation_json: row.get(10)?,
        refresh_policy_json: row.get(11)?,
        provenance_json: row.get(12)?,
        last_refreshed_at: row.get(13)?,
        next_refresh_due_at: row.get(14)?,
        created_at: row.get(15)?,
        updated_at: row.get(16)?,
    })
}

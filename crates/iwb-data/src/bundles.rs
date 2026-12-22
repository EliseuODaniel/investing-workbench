//! Immutable run bundle publishing (`data_snapshot.parquet`, `manifest.json`,
//! `response.json`, `integrity.json`) with atomic staging rename and SHA-256 verification.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{DataError, DataResult};
use crate::hash::sha256_file;
use crate::parquet_io::{write_ohlcv_parquet, OhlcvRow};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunBundleManifest {
    pub run_id: String,
    pub strategy_name: String,
    pub config_path: String,
    pub created_at: DateTime<Utc>,
    pub row_count: usize,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunBundleIntegrity {
    pub run_id: String,
    pub algorithm: String,
    pub published_at: DateTime<Utc>,
    pub files: BTreeMap<String, String>,
    pub bundle_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedBundle {
    pub bundle_dir: PathBuf,
    pub integrity: RunBundleIntegrity,
}

/// Atomically publish an immutable run bundle to `<runs_root>/<run_id>`.
///
/// Writes all artifacts into a sibling staging directory first, computes SHA-256 digests,
/// writes `integrity.json`, and atomically renames the staging directory into place.
pub fn publish_run_bundle(
    runs_root: impl AsRef<Path>,
    rows: &[OhlcvRow],
    manifest: &RunBundleManifest,
    response: &serde_json::Value,
    now: DateTime<Utc>,
) -> DataResult<PublishedBundle> {
    let root = runs_root.as_ref();
    std::fs::create_dir_all(root)?;

    let final_dir = root.join(&manifest.run_id);
    if final_dir.exists() {
        return Err(DataError::Conflict(format!(
            "immutable run bundle already exists: {}",
            final_dir.display()
        )));
    }

    let staging_dir = root.join(format!(".staging-{}-{}", manifest.run_id, Uuid::new_v4()));
    std::fs::create_dir_all(&staging_dir)?;

    let publish_result = (|| -> DataResult<RunBundleIntegrity> {
        let snapshot_path = staging_dir.join("data_snapshot.parquet");
        let manifest_path = staging_dir.join("manifest.json");
        let response_path = staging_dir.join("response.json");
        let integrity_path = staging_dir.join("integrity.json");

        write_ohlcv_parquet(&snapshot_path, rows)?;
        std::fs::write(&manifest_path, serde_json::to_vec_pretty(manifest)?)?;
        std::fs::write(&response_path, serde_json::to_vec_pretty(response)?)?;

        let mut files = BTreeMap::new();
        files.insert(
            "data_snapshot.parquet".to_string(),
            sha256_file(&snapshot_path)?,
        );
        files.insert("manifest.json".to_string(), sha256_file(&manifest_path)?);
        files.insert("response.json".to_string(), sha256_file(&response_path)?);

        let bundle_sha256 = crate::hash::sha256_json(&files)?;
        let integrity = RunBundleIntegrity {
            run_id: manifest.run_id.clone(),
            algorithm: "sha256".to_string(),
            published_at: now,
            files,
            bundle_sha256,
        };

        std::fs::write(&integrity_path, serde_json::to_vec_pretty(&integrity)?)?;
        std::fs::rename(&staging_dir, &final_dir)?;
        Ok(integrity)
    })();

    if publish_result.is_err() {
        let _ = std::fs::remove_dir_all(&staging_dir);
    }

    let integrity = publish_result?;
    Ok(PublishedBundle {
        bundle_dir: final_dir,
        integrity,
    })
}

/// Verify every file listed in `integrity.json` plus the overall `bundle_sha256`.
pub fn verify_run_bundle(bundle_dir: impl AsRef<Path>) -> DataResult<RunBundleIntegrity> {
    let dir = bundle_dir.as_ref();
    let integrity_path = dir.join("integrity.json");
    if !integrity_path.is_file() {
        return Err(DataError::NotFound(format!(
            "missing integrity.json in {}",
            dir.display()
        )));
    }
    let raw = std::fs::read(&integrity_path)?;
    let integrity: RunBundleIntegrity = serde_json::from_slice(&raw)?;

    for (rel_name, expected_sha) in &integrity.files {
        let target = dir.join(rel_name);
        if !target.is_file() {
            return Err(DataError::InvalidData(format!(
                "missing bundle artifact {rel_name}"
            )));
        }
        let actual = sha256_file(&target)?;
        if &actual != expected_sha {
            return Err(DataError::InvalidData(format!(
                "sha256 mismatch for {rel_name}: expected {expected_sha}, got {actual}"
            )));
        }
    }

    let computed_bundle_sha = crate::hash::sha256_json(&integrity.files)?;
    if computed_bundle_sha != integrity.bundle_sha256 {
        return Err(DataError::InvalidData(format!(
            "bundle_sha256 mismatch: expected {}, got {computed_bundle_sha}",
            integrity.bundle_sha256
        )));
    }

    Ok(integrity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_publish_and_integrity_verification_detects_tampering() {
        let tmp = std::env::temp_dir().join(format!("iwb_bundle_test_{}", Uuid::new_v4()));
        let now = Utc::now();
        let rows = vec![OhlcvRow {
            timestamp_ms: 1_704_067_200_000,
            open: 10.0,
            high: 11.0,
            low: 9.5,
            close: 10.5,
            volume: 1000.0,
        }];
        let manifest = RunBundleManifest {
            run_id: "run-immutable-1".into(),
            strategy_name: "buy_and_hold".into(),
            config_path: "configs/test.yaml".into(),
            created_at: now,
            row_count: rows.len(),
            metadata: serde_json::json!({"seed": 42}),
        };
        let response = serde_json::json!({"cagr": 0.14});

        let published =
            publish_run_bundle(&tmp, &rows, &manifest, &response, now).expect("publish");
        assert!(published.bundle_dir.join("data_snapshot.parquet").is_file());
        assert!(published.bundle_dir.join("integrity.json").is_file());

        // Second publish with same run_id must fail as immutable conflict
        let dup = publish_run_bundle(&tmp, &rows, &manifest, &response, now);
        assert!(matches!(dup, Err(DataError::Conflict(_))));

        // Verification passes
        let verified = verify_run_bundle(&published.bundle_dir).expect("verify");
        assert_eq!(verified.bundle_sha256, published.integrity.bundle_sha256);

        // Tampering with response.json must fail verification
        std::fs::write(published.bundle_dir.join("response.json"), b"{\"cagr\":9.99}")
            .expect("tamper");
        let tampered = verify_run_bundle(&published.bundle_dir);
        assert!(matches!(tampered, Err(DataError::InvalidData(_))));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

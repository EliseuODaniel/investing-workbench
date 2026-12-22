//! Market data cache metadata, per-key single-flight refresh, atomic file replacement,
//! calendar-aware coverage check, and bounded RFC 5861 `stale-if-error` (max 5 missing sessions).

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc, Weekday};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::db::Database;
use crate::error::{DataError, DataResult};
use crate::hash::sha256_file;
use crate::parquet_io::{read_ohlcv_parquet, write_ohlcv_parquet, OhlcvRow};
use crate::providers::MarketBar;

pub const DEFAULT_MAX_STALE_SESSIONS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachePolicy {
    pub ttl_seconds: i64,
    pub stale_if_error: bool,
}

impl Default for CachePolicy {
    fn default() -> Self {
        Self {
            ttl_seconds: 6 * 3600,
            stale_if_error: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheEntryMeta {
    pub cache_key: String,
    pub provider: String,
    pub series_id: String,
    pub file_path: String,
    pub sha256: String,
    pub fetched_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub etag: Option<String>,
    pub stale_ok: bool,
}

impl CacheEntryMeta {
    pub fn is_expired(&self, now: DateTime<Utc>) -> bool {
        now >= self.expires_at
    }

    pub fn expiry_from(now: DateTime<Utc>, policy: CachePolicy) -> DateTime<Utc> {
        now + Duration::seconds(policy.ttl_seconds)
    }
}

/// SQLite-backed store for `market_cache_meta`.
#[derive(Clone)]
pub struct MarketCacheStore {
    db: Database,
}

impl MarketCacheStore {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    pub fn upsert(&self, entry: &CacheEntryMeta) -> DataResult<()> {
        let normalized = entry.file_path.replace('\\', "/");
        self.db.with_conn(|conn| {
            conn.execute(
                "INSERT INTO market_cache_meta (
                    cache_key, provider, series_id, file_path, sha256,
                    fetched_at, expires_at, etag, stale_ok
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                ON CONFLICT(cache_key) DO UPDATE SET
                    provider = excluded.provider,
                    series_id = excluded.series_id,
                    file_path = excluded.file_path,
                    sha256 = excluded.sha256,
                    fetched_at = excluded.fetched_at,
                    expires_at = excluded.expires_at,
                    etag = excluded.etag,
                    stale_ok = excluded.stale_ok",
                (
                    &entry.cache_key,
                    &entry.provider,
                    &entry.series_id,
                    &normalized,
                    &entry.sha256,
                    entry.fetched_at.to_rfc3339(),
                    entry.expires_at.to_rfc3339(),
                    &entry.etag,
                    if entry.stale_ok { 1_i64 } else { 0_i64 },
                ),
            )?;
            Ok(())
        })
    }

    pub fn get(&self, cache_key: &str) -> DataResult<Option<CacheEntryMeta>> {
        self.db.with_conn(|conn| {
            let row = conn
                .query_row(
                    "SELECT cache_key, provider, series_id, file_path, sha256,
                            fetched_at, expires_at, etag, stale_ok
                     FROM market_cache_meta WHERE cache_key = ?1",
                    [cache_key],
                    |r| {
                        let fetched_s: String = r.get(5)?;
                        let expires_s: String = r.get(6)?;
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, String>(4)?,
                            fetched_s,
                            expires_s,
                            r.get::<_, Option<String>>(7)?,
                            r.get::<_, i64>(8)? != 0,
                        ))
                    },
                )
                .optional()?;

            match row {
                None => Ok(None),
                Some((
                    cache_key,
                    provider,
                    series_id,
                    file_path,
                    sha256,
                    fetched_s,
                    expires_s,
                    etag,
                    stale_ok,
                )) => {
                    let fetched_at = DateTime::parse_from_rfc3339(&fetched_s)
                        .map_err(|e| DataError::InvalidData(e.to_string()))?
                        .with_timezone(&Utc);
                    let expires_at = DateTime::parse_from_rfc3339(&expires_s)
                        .map_err(|e| DataError::InvalidData(e.to_string()))?
                        .with_timezone(&Utc);
                    Ok(Some(CacheEntryMeta {
                        cache_key,
                        provider,
                        series_id,
                        file_path,
                        sha256,
                        fetched_at,
                        expires_at,
                        etag,
                        stale_ok,
                    }))
                }
            }
        })
    }

    pub fn delete(&self, cache_key: &str) -> DataResult<bool> {
        self.db.with_conn(|conn| {
            let changed = conn.execute(
                "DELETE FROM market_cache_meta WHERE cache_key = ?1",
                [cache_key],
            )?;
            Ok(changed > 0)
        })
    }

    pub fn count(&self) -> DataResult<u64> {
        self.db.with_conn(|conn| {
            let count: u64 =
                conn.query_row("SELECT COUNT(*) FROM market_cache_meta", [], |r| r.get(0))?;
            Ok(count)
        })
    }
}

/// Count business days (Mon-Fri) strictly after `from_date` up to and including `to_date`.
pub fn count_missing_sessions(last_cached_date: NaiveDate, target_date: NaiveDate) -> u32 {
    if target_date <= last_cached_date {
        return 0;
    }
    let mut count = 0_u32;
    let mut cur = last_cached_date + Duration::days(1);
    while cur <= target_date {
        if !matches!(cur.weekday(), Weekday::Sat | Weekday::Sun) {
            count += 1;
        }
        cur += Duration::days(1);
    }
    count
}

/// Atomically replace a target file by writing to a temp sibling file and renaming.
pub fn atomic_write_bytes(target: impl AsRef<Path>, bytes: &[u8]) -> DataResult<()> {
    let target = target.as_ref();
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let tmp = target.with_extension(format!("tmp-{}", Uuid::new_v4()));
    std::fs::write(&tmp, bytes)?;
    atomic_replace_file(&tmp, target)
}

/// Atomically replace `target` with `tmp` (handles Windows where `rename` fails if destination exists).
pub fn atomic_replace_file(tmp: &Path, target: &Path) -> DataResult<()> {
    match std::fs::rename(tmp, target) {
        Ok(()) => Ok(()),
        Err(err) => {
            if target.exists() {
                std::fs::remove_file(target)?;
                std::fs::rename(tmp, target)?;
                Ok(())
            } else {
                let _ = std::fs::remove_file(tmp);
                Err(DataError::Io(err))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CachedSeriesOutcome {
    pub bars: Vec<MarketBar>,
    pub from_cache: bool,
    pub served_stale: bool,
    pub missing_sessions: u32,
    pub warning: Option<String>,
}

/// Per-key single-flight market series cache with atomic Parquet writes,
/// calendar-aware coverage check, and bounded RFC 5861 `stale-if-error`.
#[derive(Clone)]
pub struct SingleFlightMarketCache {
    store: MarketCacheStore,
    cache_dir: PathBuf,
    policy: CachePolicy,
    max_stale_sessions: u32,
    key_locks: Arc<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>>,
}

impl SingleFlightMarketCache {
    pub fn new(db: Database, cache_dir: impl Into<PathBuf>, policy: CachePolicy) -> Self {
        Self {
            store: MarketCacheStore::new(db),
            cache_dir: cache_dir.into(),
            policy,
            max_stale_sessions: DEFAULT_MAX_STALE_SESSIONS,
            key_locks: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn with_max_stale_sessions(mut self, max_sessions: u32) -> Self {
        self.max_stale_sessions = max_sessions;
        self
    }

    fn lock_for_key(&self, key: &str) -> DataResult<Arc<tokio::sync::Mutex<()>>> {
        let mut guard = self
            .key_locks
            .lock()
            .map_err(|e| DataError::LockPoisoned(e.to_string()))?;
        let lock = guard
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone();
        Ok(lock)
    }

    fn cache_file_path(&self, cache_key: &str) -> PathBuf {
        let safe: String = cache_key
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        self.cache_dir.join(format!("{safe}.parquet"))
    }

    /// Fetch or serve cached series using per-key single-flight serialization.
    ///
    /// - When `force_download == false` and the cached entry is fresh AND covers `target_end_date`
    ///   (0 missing business sessions), returns directly from cache.
    /// - On upstream error, if `force_download == false`, `policy.stale_if_error == true`,
    ///   and cached data exists with `missing_sessions <= max_stale_sessions` (default 5),
    ///   returns stale data with `served_stale = true` (RFC 5861 bounded stale-if-error).
    #[allow(clippy::too_many_arguments)]
    pub async fn get_or_refresh<F, Fut>(
        &self,
        cache_key: &str,
        provider: &str,
        series_id: &str,
        target_end_date: NaiveDate,
        force_download: bool,
        now: DateTime<Utc>,
        fetcher: F,
    ) -> DataResult<CachedSeriesOutcome>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = DataResult<Vec<MarketBar>>>,
    {
        let key_lock = self.lock_for_key(cache_key)?;
        let _flight_guard = key_lock.lock().await;

        let existing_meta = self.store.get(cache_key)?;
        let file_path = self.cache_file_path(cache_key);
        let existing_bars = if file_path.is_file() {
            read_ohlcv_parquet(&file_path)
                .ok()
                .map(|rows| ohlcv_to_bars(&rows))
                .filter(|b| !b.is_empty())
        } else {
            None
        };

        let existing_missing = existing_bars
            .as_ref()
            .and_then(|bars| bars.last().map(|b| count_missing_sessions(b.date, target_end_date)));

        // Fast path: fresh TTL + calendar coverage satisfied
        if !force_download {
            if let (Some(meta), Some(bars), Some(missing)) =
                (&existing_meta, &existing_bars, existing_missing)
            {
                if !meta.is_expired(now) && missing == 0 {
                    return Ok(CachedSeriesOutcome {
                        bars: bars.clone(),
                        from_cache: true,
                        served_stale: false,
                        missing_sessions: 0,
                        warning: None,
                    });
                }
            }
        }

        match fetcher().await {
            Ok(bars) => {
                let rows = bars_to_ohlcv(&bars);
                std::fs::create_dir_all(&self.cache_dir)?;
                let tmp_path = file_path.with_extension(format!("parquet.tmp-{}", Uuid::new_v4()));
                write_ohlcv_parquet(&tmp_path, &rows)?;
                atomic_replace_file(&tmp_path, &file_path)?;

                let sha = sha256_file(&file_path)?;
                let meta = CacheEntryMeta {
                    cache_key: cache_key.to_string(),
                    provider: provider.to_string(),
                    series_id: series_id.to_string(),
                    file_path: file_path.to_string_lossy().replace('\\', "/"),
                    sha256: sha,
                    fetched_at: now,
                    expires_at: CacheEntryMeta::expiry_from(now, self.policy),
                    etag: None,
                    stale_ok: self.policy.stale_if_error,
                };
                self.store.upsert(&meta)?;

                let missing = bars
                    .last()
                    .map(|b| count_missing_sessions(b.date, target_end_date))
                    .unwrap_or(0);
                Ok(CachedSeriesOutcome {
                    bars,
                    from_cache: false,
                    served_stale: false,
                    missing_sessions: missing,
                    warning: None,
                })
            }
            Err(upstream_err) => {
                if !force_download && self.policy.stale_if_error {
                    if let (Some(bars), Some(missing)) = (existing_bars, existing_missing) {
                        if missing <= self.max_stale_sessions {
                            return Ok(CachedSeriesOutcome {
                                bars,
                                from_cache: true,
                                served_stale: true,
                                missing_sessions: missing,
                                warning: Some(format!(
                                    "RFC 5861 stale-if-error fallback ({missing} missing sessions <= {}): {upstream_err}",
                                    self.max_stale_sessions
                                )),
                            });
                        }
                    }
                }
                Err(upstream_err)
            }
        }
    }
}

fn bars_to_ohlcv(bars: &[MarketBar]) -> Vec<OhlcvRow> {
    bars.iter()
        .map(|b| OhlcvRow {
            timestamp_ms: b
                .date
                .and_hms_opt(0, 0, 0)
                .map(|dt| dt.and_utc().timestamp_millis())
                .unwrap_or(0),
            open: b.open,
            high: b.high,
            low: b.low,
            close: b.close,
            volume: b.volume,
        })
        .collect()
}

fn ohlcv_to_bars(rows: &[OhlcvRow]) -> Vec<MarketBar> {
    rows.iter()
        .filter_map(|r| {
            let date = DateTime::from_timestamp_millis(r.timestamp_ms)?.date_naive();
            Some(MarketBar {
                date,
                open: r.open,
                high: r.high,
                low: r.low,
                close: r.close,
                volume: r.volume,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn sample_bar(y: i32, m: u32, d: u32, close: f64) -> MarketBar {
        MarketBar {
            date: NaiveDate::from_ymd_opt(y, m, d).unwrap(),
            open: close,
            high: close,
            low: close,
            close,
            volume: 100.0,
        }
    }

    #[test]
    fn missing_sessions_skips_weekends() {
        // Fri 2025-01-03 to Mon 2025-01-06 is 1 trading session
        let fri = NaiveDate::from_ymd_opt(2025, 1, 3).unwrap();
        let mon = NaiveDate::from_ymd_opt(2025, 1, 6).unwrap();
        assert_eq!(count_missing_sessions(fri, mon), 1);

        // Fri 2025-01-03 to Fri 2025-01-10 is 5 trading sessions
        let next_fri = NaiveDate::from_ymd_opt(2025, 1, 10).unwrap();
        assert_eq!(count_missing_sessions(fri, next_fri), 5);
    }

    #[tokio::test]
    async fn single_flight_and_bounded_stale_if_error() {
        let db = Database::open_in_memory().expect("db");
        let tmp = std::env::temp_dir().join(format!("iwb_cache_test_{}", Uuid::new_v4()));
        let cache = SingleFlightMarketCache::new(db, &tmp, CachePolicy::default());
        let now = Utc::now();
        let d1 = NaiveDate::from_ymd_opt(2025, 1, 3).unwrap();

        let calls = Arc::new(AtomicUsize::new(0));
        let c1 = calls.clone();
        let res = cache
            .get_or_refresh("yahoo:BOVA11", "yahoo", "BOVA11", d1, false, now, || async move {
                c1.fetch_add(1, Ordering::SeqCst);
                Ok(vec![sample_bar(2025, 1, 3, 120.0)])
            })
            .await
            .expect("initial fetch");
        assert!(!res.from_cache);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // Second call within TTL and covered date hits cache without calling fetcher
        let c2 = calls.clone();
        let hit = cache
            .get_or_refresh("yahoo:BOVA11", "yahoo", "BOVA11", d1, false, now, || async move {
                c2.fetch_add(1, Ordering::SeqCst);
                Ok(vec![sample_bar(2025, 1, 3, 999.0)])
            })
            .await
            .expect("cache hit");
        assert!(hit.from_cache);
        assert!(!hit.served_stale);
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // Upstream fails 3 sessions later -> RFC 5861 stale-if-error serves cached data
        let d_plus_3 = NaiveDate::from_ymd_opt(2025, 1, 8).unwrap();
        let stale = cache
            .get_or_refresh(
                "yahoo:BOVA11",
                "yahoo",
                "BOVA11",
                d_plus_3,
                false,
                now + Duration::hours(12),
                || async { Err(DataError::InvalidData("upstream 503".into())) },
            )
            .await
            .expect("stale fallback");
        assert!(stale.served_stale);
        assert_eq!(stale.missing_sessions, 3);

        // Upstream fails 6 sessions later (> 5) -> must error
        let d_plus_6 = NaiveDate::from_ymd_opt(2025, 1, 13).unwrap();
        let too_stale = cache
            .get_or_refresh(
                "yahoo:BOVA11",
                "yahoo",
                "BOVA11",
                d_plus_6,
                false,
                now + Duration::hours(12),
                || async { Err(DataError::InvalidData("upstream 503".into())) },
            )
            .await;
        assert!(too_stale.is_err());

        // force_download=true disables stale-if-error even when missing <= 5
        let forced_err = cache
            .get_or_refresh(
                "yahoo:BOVA11",
                "yahoo",
                "BOVA11",
                d_plus_3,
                true,
                now,
                || async { Err(DataError::InvalidData("upstream 503".into())) },
            )
            .await;
        assert!(forced_err.is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}

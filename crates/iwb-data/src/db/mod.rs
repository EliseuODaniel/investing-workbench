pub mod assistant;
pub mod datasets;
pub mod jobs;
pub mod migrations;
pub mod radars;
pub mod runs;
pub mod workspaces;

use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::cache::MarketCacheStore;
use crate::error::{DataError, DataResult};

pub use assistant::{AssistantRepository, AssistantThreadRecord, AssistantTurnRecord};
pub use datasets::{DatasetRecord, DatasetRefreshPolicy, DatasetRepository, to_posix_path};
pub use jobs::{EnqueueResult, JobRecord, JobRepository, PairsJobRecord, PairsJobRepository};
pub use radars::{PairsRadarRecord, RadarRepository, StrategyRadarRecord, StrategySetupRunRecord};
pub use runs::{RunRecord, RunRepository};
pub use workspaces::{
    AllocationWorkspaceRecord, InvestmentPortfolioRecord, ResearchWorkspaceRecord,
    WorkspaceRepository,
};

#[derive(Debug, Clone, Default)]
pub struct TableCounts {
    pub runs: u64,
    pub jobs: u64,
    pub datasets: u64,
}

/// Thread-safe handle to the Investing Workbench SQLite WAL database.
#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    /// Open a persistent SQLite database file, configure WAL mode, and apply migrations.
    pub fn open_file(path: impl AsRef<Path>) -> DataResult<Self> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(path_ref)?;
        Self::configure_and_migrate(conn, true)
    }

    /// Open an isolated in-memory SQLite database (useful for tests) and apply migrations.
    pub fn open_in_memory() -> DataResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::configure_and_migrate(conn, false)
    }

    fn configure_and_migrate(conn: Connection, enable_wal: bool) -> DataResult<Self> {
        if enable_wal {
            conn.pragma_update(None, "journal_mode", "WAL")?;
        }
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000_i64)?;
        migrations::run_migrations(&conn)?;
        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Execute a closure with exclusive access to the underlying `rusqlite::Connection`.
    pub fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> DataResult<T>) -> DataResult<T> {
        let guard = self
            .conn
            .lock()
            .map_err(|e| DataError::LockPoisoned(e.to_string()))?;
        f(&guard)
    }

    /// Execute a closure inside a `BEGIN IMMEDIATE` SQLite transaction.
    pub fn with_immediate_tx<T>(
        &self,
        f: impl FnOnce(&Transaction<'_>) -> DataResult<T>,
    ) -> DataResult<T> {
        let mut guard = self
            .conn
            .lock()
            .map_err(|e| DataError::LockPoisoned(e.to_string()))?;
        let tx = guard.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let out = f(&tx)?;
        tx.commit()?;
        Ok(out)
    }

    /// Return current schema migration version.
    pub fn schema_version(&self) -> DataResult<i64> {
        self.with_conn(|conn| {
            let version: i64 = conn.query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )?;
            Ok(version)
        })
    }

    /// Return summary counts for system status reporting.
    pub fn summary_counts(&self) -> DataResult<TableCounts> {
        self.with_conn(|conn| {
            let runs: u64 = conn.query_row("SELECT COUNT(*) FROM runs", [], |r| r.get(0))?;
            let jobs: u64 = conn.query_row("SELECT COUNT(*) FROM jobs", [], |r| r.get(0))?;
            let datasets: u64 =
                conn.query_row("SELECT COUNT(*) FROM datasets", [], |r| r.get(0))?;
            Ok(TableCounts {
                runs,
                jobs,
                datasets,
            })
        })
    }

    pub fn runs(&self) -> RunRepository {
        RunRepository::new(self.clone())
    }

    pub fn jobs(&self) -> JobRepository {
        JobRepository::new(self.clone())
    }

    pub fn pairs_jobs(&self) -> PairsJobRepository {
        PairsJobRepository::new(self.clone())
    }

    pub fn datasets(&self) -> DatasetRepository {
        DatasetRepository::new(self.clone())
    }

    pub fn workspaces(&self) -> WorkspaceRepository {
        WorkspaceRepository::new(self.clone())
    }

    pub fn radars(&self) -> RadarRepository {
        RadarRepository::new(self.clone())
    }

    pub fn assistant(&self) -> AssistantRepository {
        AssistantRepository::new(self.clone())
    }

    pub fn market_cache(&self) -> MarketCacheStore {
        MarketCacheStore::new(self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};

    #[test]
    fn in_memory_database_runs_all_migrations_idempotently() {
        let db = Database::open_in_memory().expect("open in-memory db");
        assert_eq!(db.schema_version().expect("version"), 2);

        // Re-running migrations must be a no-op.
        db.with_conn(|conn| {
            migrations::run_migrations(conn)?;
            Ok(())
        })
        .expect("re-run migrations");

        let expected_tables = [
            "runs",
            "jobs",
            "pairs_jobs",
            "datasets",
            "research_workspaces",
            "allocation_workspaces",
            "investment_portfolios",
            "strategy_radar",
            "strategy_setup_runs",
            "pairs_radar",
            "assistant_threads",
            "assistant_turns",
            "market_cache_meta",
        ];

        db.with_conn(|conn| {
            for table in expected_tables {
                let exists: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                    [table],
                    |row| row.get(0),
                )?;
                assert_eq!(exists, 1, "missing table: {table}");
            }
            Ok(())
        })
        .expect("verify tables");
    }

    #[test]
    fn job_queue_leases_fencing_cancel_resume_and_recovery() {
        let db = Database::open_in_memory().expect("db");
        let jobs = db.jobs();
        let t0 = Utc::now();

        // Idempotent enqueue
        let first = jobs.enqueue("key-1", "backtest", r#"{"a":1}"#, t0).expect("enqueue 1");
        assert!(first.created);
        let dup = jobs.enqueue("key-1", "backtest", r#"{"a":2}"#, t0).expect("enqueue dup");
        assert!(!dup.created);
        assert_eq!(first.record.job_id, dup.record.job_id);

        // Claim advances fencing_token to 1
        let claimed = jobs
            .claim_next("worker-A", 30, t0)
            .expect("claim")
            .expect("some job");
        assert_eq!(claimed.status, "running");
        assert_eq!(claimed.fencing_token, 1);
        assert_eq!(claimed.attempts, 1);
        assert_eq!(claimed.lease_owner.as_deref(), Some("worker-A"));

        // Heartbeat with valid fencing token succeeds
        let hb = jobs
            .heartbeat(
                &claimed.job_id,
                "worker-A",
                1,
                30,
                Some(45.0),
                Some("halfway"),
                t0 + Duration::seconds(10),
            )
            .expect("heartbeat ok");
        assert_eq!(hb.progress_pct, 45.0);
        assert!(hb.events_json.contains("halfway"));

        // Heartbeat with wrong fencing token is rejected
        let stale_hb = jobs.heartbeat(
            &claimed.job_id,
            "worker-A",
            99,
            30,
            Some(60.0),
            None,
            t0 + Duration::seconds(11),
        );
        assert!(matches!(stale_hb, Err(DataError::Conflict(_))));

        // Lease expires at t0 + 40s; recover at t0 + 50s
        let recovered = jobs
            .recover_expired_leases(t0 + Duration::seconds(50))
            .expect("recover");
        assert_eq!(recovered, vec![claimed.job_id.clone()]);

        // Worker-B claims it; fencing_token becomes 2
        let claimed_b = jobs
            .claim_next("worker-B", 60, t0 + Duration::seconds(51))
            .expect("claim b")
            .expect("job");
        assert_eq!(claimed_b.fencing_token, 2);
        assert_eq!(claimed_b.attempts, 2);

        // Stale worker-A (token 1) cannot complete it
        let stale_complete = jobs.complete(
            &claimed.job_id,
            1,
            Some("run-stale"),
            t0 + Duration::seconds(52),
        );
        assert!(matches!(stale_complete, Err(DataError::Conflict(_))));

        // Worker-B fails it, then resume re-queues it, then cancel cancels it
        jobs.fail(&claimed.job_id, 2, "transient boom", t0 + Duration::seconds(53))
            .expect("fail");
        let resumed = jobs
            .resume(&claimed.job_id, t0 + Duration::seconds(54))
            .expect("resume");
        assert_eq!(resumed.status, "queued");

        let cancelled = jobs
            .cancel(&claimed.job_id, t0 + Duration::seconds(55))
            .expect("cancel");
        assert_eq!(cancelled.status, "cancelled");
        assert!(cancelled.cancel_requested);
    }

    #[test]
    fn all_repositories_crud_roundtrip() {
        let db = Database::open_in_memory().expect("db");
        let now = Utc::now();
        let ts = now.to_rfc3339();

        // runs
        let run = RunRecord {
            run_id: "run-001".into(),
            config_path: "configs/sample.yaml".into(),
            strategy_name: "sma_cross".into(),
            status: "completed".into(),
            metrics_json: r#"{"cagr":0.12}"#.into(),
            manifest_json: r#"{"version":2}"#.into(),
            result_json: r#"{"ok":true}"#.into(),
            artifact_sha256: Some("abc123".into()),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        };
        db.runs().upsert(&run).expect("upsert run");
        assert_eq!(db.runs().get("run-001").expect("get").as_ref(), Some(&run));

        // pairs_jobs
        let pj = db
            .pairs_jobs()
            .enqueue("pair-key-1", "PETR4", "PETR3", "{}", now)
            .expect("enqueue pair");
        assert!(pj.created);
        let pj_claimed = db
            .pairs_jobs()
            .claim_next("worker-1", 30, now)
            .expect("claim")
            .expect("some");
        assert_eq!(pj_claimed.fencing_token, 1);
        db.pairs_jobs()
            .complete(&pj_claimed.job_id, 1, r#"{"adf":-3.5}"#, now)
            .expect("complete pair");

        // workspaces & portfolios
        let ws = db.workspaces();
        ws.upsert_research(&ResearchWorkspaceRecord {
            workspace_id: "rw-1".into(),
            name: "BR Macro".into(),
            description: "SELIC vs IBOV".into(),
            state_json: "{}".into(),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        })
        .expect("rw");
        ws.upsert_allocation(&AllocationWorkspaceRecord {
            workspace_id: "aw-1".into(),
            name: "Core 60/40".into(),
            objective: "max_sharpe".into(),
            spec_json: "{}".into(),
            result_json: Some("{}".into()),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        })
        .expect("aw");
        ws.upsert_portfolio(&InvestmentPortfolioRecord {
            portfolio_id: "pf-1".into(),
            name: "Long Term".into(),
            currency: "BRL".into(),
            rebalance_frequency: "quarterly".into(),
            components_json: r#"[{"asset":"BOVA11","weight":0.5}]"#.into(),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        })
        .expect("pf");
        assert_eq!(ws.list_research().expect("list rw").len(), 1);
        assert_eq!(ws.list_allocations().expect("list aw").len(), 1);
        assert_eq!(ws.list_portfolios().expect("list pf").len(), 1);

        // radars
        let rad = db.radars();
        rad.upsert_strategy_radar(&StrategyRadarRecord {
            radar_id: "sr-1".into(),
            strategy_id: "momentum".into(),
            asset_id: "BOVA11".into(),
            signal_state: "long".into(),
            score: 0.85,
            payload_json: "{}".into(),
            evaluated_at: ts.clone(),
        })
        .expect("sr");
        rad.upsert_setup_run(&StrategySetupRunRecord {
            setup_run_id: "ssr-1".into(),
            strategy_id: "momentum".into(),
            asset_id: "BOVA11".into(),
            status: "completed".into(),
            params_json: "{}".into(),
            result_json: Some("{}".into()),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        })
        .expect("ssr");
        rad.upsert_pairs_radar(&PairsRadarRecord {
            pair_id: "pr-1".into(),
            leg_a: "ITUB4".into(),
            leg_b: "BBDC4".into(),
            adf_statistic: -3.8,
            p_value: 0.01,
            hedge_ratio: 1.4,
            half_life_days: Some(12.5),
            current_zscore: -2.1,
            payload_json: "{}".into(),
            evaluated_at: ts.clone(),
        })
        .expect("pr");
        assert_eq!(rad.list_strategy_radar().expect("sr list").len(), 1);
        assert_eq!(rad.list_setup_runs(10).expect("ssr list").len(), 1);
        assert_eq!(rad.list_pairs_radar().expect("pr list").len(), 1);

        // assistant threads + FinAO audit turn
        let asst = db.assistant();
        asst.upsert_thread(&AssistantThreadRecord {
            thread_id: "th-1".into(),
            title: "SELIC Study".into(),
            study_context_json: r#"{"study_kind":"fixed_income"}"#.into(),
            created_at: ts.clone(),
            updated_at: ts.clone(),
        })
        .expect("thread");
        asst.append_turn(&AssistantTurnRecord {
            turn_id: "turn-1".into(),
            thread_id: "th-1".into(),
            role: "assistant".into(),
            content: "Historical analysis only.".into(),
            surface_path: Some("/fixed-income".into()),
            study_context_json: r#"{"study_kind":"fixed_income"}"#.into(),
            provider: Some("adro_bridge".into()),
            model: Some("gemini-4-neon".into()),
            effort: Some("high".into()),
            latency_ms: Some(420),
            prompt_tokens: Some(120),
            completion_tokens: Some(85),
            visual_blocks_json: "[]".into(),
            guardrail_warnings_json: "[]".into(),
            created_at: ts.clone(),
        })
        .expect("turn");
        let turns = asst.list_turns("th-1").expect("turns");
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].model.as_deref(), Some("gemini-4-neon"));
        assert_eq!(turns[0].latency_ms, Some(420));
    }
}

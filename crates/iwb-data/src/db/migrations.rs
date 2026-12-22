use rusqlite::Connection;

use crate::error::DataResult;

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial_v2_schema",
        sql: r#"
CREATE TABLE IF NOT EXISTS runs (
    run_id TEXT PRIMARY KEY,
    config_path TEXT NOT NULL,
    strategy_name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'completed',
    metrics_json TEXT NOT NULL,
    manifest_json TEXT NOT NULL,
    result_json TEXT NOT NULL,
    artifact_sha256 TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS jobs (
    job_id TEXT PRIMARY KEY,
    idempotency_key TEXT NOT NULL UNIQUE,
    job_kind TEXT NOT NULL DEFAULT 'backtest',
    status TEXT NOT NULL,
    progress_pct REAL NOT NULL DEFAULT 0.0,
    request_json TEXT NOT NULL,
    run_id TEXT,
    error_message TEXT,
    events_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS pairs_jobs (
    job_id TEXT PRIMARY KEY,
    leg_a TEXT NOT NULL,
    leg_b TEXT NOT NULL,
    status TEXT NOT NULL,
    request_json TEXT NOT NULL,
    result_json TEXT,
    error_message TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS datasets (
    dataset_id TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    provider TEXT NOT NULL,
    asset_class TEXT NOT NULL,
    file_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    row_count INTEGER NOT NULL DEFAULT 0,
    start_date TEXT,
    end_date TEXT,
    metadata_json TEXT NOT NULL DEFAULT '{}',
    validation_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS research_workspaces (
    workspace_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    state_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS allocation_workspaces (
    workspace_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    objective TEXT NOT NULL,
    spec_json TEXT NOT NULL,
    result_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS investment_portfolios (
    portfolio_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    currency TEXT NOT NULL DEFAULT 'BRL',
    rebalance_frequency TEXT NOT NULL DEFAULT 'never',
    components_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS strategy_radar (
    radar_id TEXT PRIMARY KEY,
    strategy_id TEXT NOT NULL,
    asset_id TEXT NOT NULL,
    signal_state TEXT NOT NULL,
    score REAL NOT NULL DEFAULT 0.0,
    payload_json TEXT NOT NULL DEFAULT '{}',
    evaluated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS strategy_setup_runs (
    setup_run_id TEXT PRIMARY KEY,
    strategy_id TEXT NOT NULL,
    asset_id TEXT NOT NULL,
    status TEXT NOT NULL,
    params_json TEXT NOT NULL DEFAULT '{}',
    result_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS pairs_radar (
    pair_id TEXT PRIMARY KEY,
    leg_a TEXT NOT NULL,
    leg_b TEXT NOT NULL,
    adf_statistic REAL NOT NULL,
    p_value REAL NOT NULL,
    hedge_ratio REAL NOT NULL,
    half_life_days REAL,
    current_zscore REAL NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    evaluated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS assistant_threads (
    thread_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    study_context_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS assistant_turns (
    turn_id TEXT PRIMARY KEY,
    thread_id TEXT NOT NULL REFERENCES assistant_threads(thread_id) ON DELETE CASCADE,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    visual_specs_json TEXT NOT NULL DEFAULT '[]',
    provider_id TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS market_cache_meta (
    cache_key TEXT PRIMARY KEY,
    provider TEXT NOT NULL,
    series_id TEXT NOT NULL,
    file_path TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    fetched_at TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    etag TEXT,
    stale_ok INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_runs_created_at ON runs(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_jobs_status ON jobs(status, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_pairs_jobs_status ON pairs_jobs(status, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_assistant_turns_thread ON assistant_turns(thread_id, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_market_cache_meta_expires ON market_cache_meta(expires_at);
"#,
    },
    Migration {
        version: 2,
        name: "leases_fencing_refresh_and_finao_audit",
        sql: r#"
ALTER TABLE jobs ADD COLUMN lease_owner TEXT;
ALTER TABLE jobs ADD COLUMN lease_expires_at TEXT;
ALTER TABLE jobs ADD COLUMN fencing_token INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN heartbeat_at TEXT;
ALTER TABLE jobs ADD COLUMN cancel_requested INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;

ALTER TABLE pairs_jobs ADD COLUMN idempotency_key TEXT;
ALTER TABLE pairs_jobs ADD COLUMN progress_pct REAL NOT NULL DEFAULT 0.0;
ALTER TABLE pairs_jobs ADD COLUMN lease_owner TEXT;
ALTER TABLE pairs_jobs ADD COLUMN lease_expires_at TEXT;
ALTER TABLE pairs_jobs ADD COLUMN fencing_token INTEGER NOT NULL DEFAULT 0;
ALTER TABLE pairs_jobs ADD COLUMN heartbeat_at TEXT;
ALTER TABLE pairs_jobs ADD COLUMN cancel_requested INTEGER NOT NULL DEFAULT 0;
ALTER TABLE pairs_jobs ADD COLUMN attempts INTEGER NOT NULL DEFAULT 0;

ALTER TABLE datasets ADD COLUMN refresh_policy_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE datasets ADD COLUMN provenance_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE datasets ADD COLUMN last_refreshed_at TEXT;
ALTER TABLE datasets ADD COLUMN next_refresh_due_at TEXT;

ALTER TABLE assistant_turns ADD COLUMN surface_path TEXT;
ALTER TABLE assistant_turns ADD COLUMN study_context_json TEXT NOT NULL DEFAULT '{}';
ALTER TABLE assistant_turns ADD COLUMN model TEXT;
ALTER TABLE assistant_turns ADD COLUMN effort TEXT;
ALTER TABLE assistant_turns ADD COLUMN latency_ms INTEGER;
ALTER TABLE assistant_turns ADD COLUMN prompt_tokens INTEGER;
ALTER TABLE assistant_turns ADD COLUMN completion_tokens INTEGER;
ALTER TABLE assistant_turns ADD COLUMN guardrail_warnings_json TEXT NOT NULL DEFAULT '[]';

CREATE INDEX IF NOT EXISTS idx_jobs_lease ON jobs(status, lease_expires_at);
CREATE INDEX IF NOT EXISTS idx_pairs_jobs_lease ON pairs_jobs(status, lease_expires_at);
CREATE UNIQUE INDEX IF NOT EXISTS idx_pairs_jobs_idempotency
    ON pairs_jobs(idempotency_key) WHERE idempotency_key IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_datasets_refresh_due ON datasets(next_refresh_due_at);
"#,
    },
];

/// Apply all pending versioned migrations inside transactions.
pub fn run_migrations(conn: &Connection) -> DataResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        );",
    )?;

    let current_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    for migration in MIGRATIONS {
        if migration.version > current_version {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(migration.sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                (migration.version, migration.name),
            )?;
            tx.commit()?;
        }
    }

    Ok(())
}

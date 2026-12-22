//! Persistence, SQLite WAL migrations & repositories, immutable run bundles,
//! Parquet/Arrow I/O, SHA-256 provenance, market data providers, and single-flight cache layer
//! for Investing Workbench v2.

pub mod bundles;
pub mod cache;
pub mod db;
pub mod error;
pub mod hash;
pub mod parquet_io;
pub mod providers;

pub use bundles::{
    publish_run_bundle, verify_run_bundle, PublishedBundle, RunBundleIntegrity, RunBundleManifest,
};
pub use cache::{
    atomic_replace_file, atomic_write_bytes, count_missing_sessions, CacheEntryMeta, CachePolicy,
    CachedSeriesOutcome, MarketCacheStore, SingleFlightMarketCache, DEFAULT_MAX_STALE_SESSIONS,
};
pub use db::{
    AllocationWorkspaceRecord, AssistantRepository, AssistantThreadRecord, AssistantTurnRecord,
    Database, DatasetRecord, DatasetRefreshPolicy, DatasetRepository, EnqueueResult,
    InvestmentPortfolioRecord, JobRecord, JobRepository, PairsJobRecord, PairsJobRepository,
    PairsRadarRecord, RadarRepository, ResearchWorkspaceRecord, RunRecord, RunRepository,
    StrategyRadarRecord, StrategySetupRunRecord, TableCounts, WorkspaceRepository,
};
pub use error::{DataError, DataResult};
pub use parquet_io::{read_ohlcv_full_parquet, OhlcvFullRow};

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::task::AbortHandle;

use iwb_ai::{AdroBridgeProvider, CloudApiConfig, CloudApiProvider};
use iwb_data::Database;

/// Live in-memory state of an asynchronous assistant turn (also persisted to SQLite on completion).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveAssistantTurn {
    pub turn_id: String,
    pub thread_id: String,
    pub status: String,
    pub reply: Option<String>,
    pub error: Option<String>,
    pub model_label: Option<String>,
    pub warnings: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip)]
    pub abort_handle: Option<AbortHandle>,
}

/// Lightweight atomic HTTP/runtime metrics exposed at `/api/v1/system/metrics`.
#[derive(Debug, Default)]
pub struct ServerMetrics {
    pub requests_total: AtomicU64,
    pub errors_total: AtomicU64,
    pub assistant_turns_total: AtomicU64,
    pub comparisons_total: AtomicU64,
    pub backtests_total: AtomicU64,
}

impl ServerMetrics {
    pub fn record_request(&self) {
        self.requests_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_error(&self) {
        self.errors_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_assistant_turn(&self) {
        self.assistant_turns_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_comparison(&self) {
        self.comparisons_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_backtest(&self) {
        self.backtests_total.fetch_add(1, Ordering::Relaxed);
    }
}

/// Shared application state injected into Axum handlers and middlewares.
#[derive(Clone)]
pub struct AppState {
    inner: Arc<AppStateInner>,
}

struct AppStateInner {
    db: Database,
    workspace_root: PathBuf,
    adro_bridge: AdroBridgeProvider,
    cloud_gemini: CloudApiProvider,
    cloud_openai: CloudApiProvider,
    assistant_turns: Mutex<HashMap<String, LiveAssistantTurn>>,
    quant_artifacts: Mutex<HashMap<String, serde_json::Value>>,
    metrics: Arc<ServerMetrics>,
    version: String,
    started_at: DateTime<Utc>,
    bind_host: String,
    allow_non_loopback: bool,
    base_path: Option<String>,
}

impl AppState {
    pub fn new(db: Database, bind_host: String, allow_non_loopback: bool) -> Self {
        let workspace_root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self::with_workspace_root(db, bind_host, allow_non_loopback, workspace_root)
    }

    pub fn with_workspace_root(
        db: Database,
        bind_host: String,
        allow_non_loopback: bool,
        workspace_root: PathBuf,
    ) -> Self {
        let base_path = std::env::var("IWB_BASE_PATH")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty() && s != "/");

        Self {
            inner: Arc::new(AppStateInner {
                db,
                workspace_root,
                adro_bridge: AdroBridgeProvider::from_env(),
                cloud_gemini: CloudApiProvider::new(CloudApiConfig::gemini()),
                cloud_openai: CloudApiProvider::new(CloudApiConfig::openai()),
                assistant_turns: Mutex::new(HashMap::new()),
                quant_artifacts: Mutex::new(HashMap::new()),
                metrics: Arc::new(ServerMetrics::default()),
                version: env!("CARGO_PKG_VERSION").to_string(),
                started_at: Utc::now(),
                bind_host,
                allow_non_loopback,
                base_path,
            }),
        }
    }

    pub fn db(&self) -> &Database {
        &self.inner.db
    }

    pub fn workspace_root(&self) -> &Path {
        &self.inner.workspace_root
    }

    pub fn adro_bridge(&self) -> &AdroBridgeProvider {
        &self.inner.adro_bridge
    }

    pub fn cloud_gemini(&self) -> &CloudApiProvider {
        &self.inner.cloud_gemini
    }

    pub fn cloud_openai(&self) -> &CloudApiProvider {
        &self.inner.cloud_openai
    }

    pub fn metrics(&self) -> &Arc<ServerMetrics> {
        &self.inner.metrics
    }

    pub fn version(&self) -> &str {
        &self.inner.version
    }

    pub fn started_at(&self) -> DateTime<Utc> {
        self.inner.started_at
    }

    pub fn bind_host(&self) -> &str {
        &self.inner.bind_host
    }

    pub fn allow_non_loopback(&self) -> bool {
        self.inner.allow_non_loopback
    }

    pub fn base_path(&self) -> Option<&str> {
        self.inner.base_path.as_deref()
    }

    pub fn put_turn(&self, turn: LiveAssistantTurn) {
        if let Ok(mut map) = self.inner.assistant_turns.lock() {
            map.insert(turn.turn_id.clone(), turn);
        }
    }

    pub fn get_turn(&self, turn_id: &str) -> Option<LiveAssistantTurn> {
        self.inner
            .assistant_turns
            .lock()
            .ok()
            .and_then(|map| map.get(turn_id).cloned())
    }

    pub fn update_turn(&self, turn_id: &str, f: impl FnOnce(&mut LiveAssistantTurn)) -> Option<LiveAssistantTurn> {
        if let Ok(mut map) = self.inner.assistant_turns.lock() {
            if let Some(entry) = map.get_mut(turn_id) {
                f(entry);
                entry.updated_at = Utc::now();
                return Some(entry.clone());
            }
        }
        None
    }

    pub fn store_quant_artifact(&self, key: impl Into<String>, value: serde_json::Value) {
        if let Ok(mut map) = self.inner.quant_artifacts.lock() {
            map.insert(key.into(), value);
        }
    }

    pub fn get_quant_artifact(&self, key: &str) -> Option<serde_json::Value> {
        self.inner
            .quant_artifacts
            .lock()
            .ok()
            .and_then(|map| map.get(key).cloned())
    }

    pub fn list_quant_artifacts_with_prefix(&self, prefix: &str) -> Vec<serde_json::Value> {
        self.inner
            .quant_artifacts
            .lock()
            .ok()
            .map(|map| {
                map.iter()
                    .filter(|(k, _)| k.starts_with(prefix))
                    .map(|(_, v)| v.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

//! Adro Diamond-style HTTP bridge provider (`agy_bridge_server.py`) — ZERO local LLM.
//!
//! Connects to the local authenticated bridge (`http://127.0.0.1:18777` by default),
//! supports `POST /v1/turn` (or `IWB_AI_BRIDGE_INVEST_PATH`) for Antigravity CLI models
//! and `POST /v1/turn/codex` for Codex models, plus `GET /health` probing.

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::context::{serialize_bounded_context, MAX_STUDY_CONTEXT_BYTES};
use crate::error::{AiError, AiResult};
use crate::guardrails::{run_response_guardrails, validate_prompt};
use crate::provider::LlmProvider;
use crate::types::{LlmMessage, LlmRequest, LlmResponse, LlmRole, LlmTokenUsage};

pub const DEFAULT_BRIDGE_URL: &str = "http://127.0.0.1:18777";
pub const DEFAULT_INVEST_PATH: &str = "/v1/turn";
pub const CODEX_TURN_PATH: &str = "/v1/turn/codex";
pub const DEFAULT_AGY_MODEL: &str = "gemini-4-neon";
pub const DEFAULT_AGY_EFFORT: &str = "high";

pub const AGY_MODELS: &[&str] = &[
    "gemini-4-neon",
    "gemini-4-carbon",
    "gemini-4-hydrogen",
    "claude-sonnet-5-5",
];

pub const AGY_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh"];
pub const CODEX_MODELS: &[&str] = &["codex-chatgpt", "codex-agent"];
pub const CODEX_EFFORTS: &[&str] = &["low", "medium", "high"];

/// Dedicated financial research system preamble sent with `raw_prompt: true`.
pub const IWB_FINANCE_SYSTEM_PREAMBLE: &str = "\
You are the quantitative research assistant for Investing Workbench v2 (Brazilian & global markets). \
Ground every explanation strictly in the supplied ActiveStudyContext metrics, dates, and warnings. \
Never invent numbers, backtest metrics, or tax rates not present in the context. \
All analysis is for historical simulation and educational research only — NOT personalized financial advice. \
Always include a brief non-recommendation historical research disclosure. \
When structured visuals help clarity, you may emit fenced ```iwb-visual JSON blocks with \
kind in [\"metrics\", \"steps\", \"comparison\", \"bars\", \"action_chip\"] and allowlisted action_ids \
[\"apply_comparison\", \"open_preset\", \"open_fixed_income_gross_up\", \"open_stress_test\", \
\"run_montecarlo\", \"open_allocation\", \"open_pairs_lab\"]. \
If showing portfolio weights, ensure they are non-negative and sum to 100%. \
Never print or expose tokens, API keys, or credentials.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeHealthStatus {
    pub healthy: bool,
    pub degraded: bool,
    pub endpoint_url: String,
    pub provider: String,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdroBridgeConfig {
    pub endpoint_url: String,
    /// Bearer token for bridge authentication. Never logged or printed.
    #[serde(skip_serializing)]
    pub token: Option<String>,
    /// Route path for Antigravity CLI turns (default `/v1/turn`, ready for `/v1/turn/invest`).
    pub invest_path: String,
    pub default_model: String,
    pub default_effort: String,
    pub timeout_ms: u64,
}

impl fmt::Debug for AdroBridgeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdroBridgeConfig")
            .field("endpoint_url", &self.endpoint_url)
            .field(
                "token",
                &self.token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("invest_path", &self.invest_path)
            .field("default_model", &self.default_model)
            .field("default_effort", &self.default_effort)
            .field("timeout_ms", &self.timeout_ms)
            .finish()
    }
}

impl Default for AdroBridgeConfig {
    fn default() -> Self {
        Self {
            endpoint_url: DEFAULT_BRIDGE_URL.to_string(),
            token: None,
            invest_path: DEFAULT_INVEST_PATH.to_string(),
            default_model: DEFAULT_AGY_MODEL.to_string(),
            default_effort: DEFAULT_AGY_EFFORT.to_string(),
            timeout_ms: 120_000,
        }
    }
}

impl AdroBridgeConfig {
    /// Load configuration from environment variables and standard Windows token fallback:
    /// - `IWB_AI_BRIDGE_URL` (default `http://127.0.0.1:18777`)
    /// - `IWB_AI_BRIDGE_TOKEN` -> `AGY_BRIDGE_TOKEN` -> `%LOCALAPPDATA%\EdannielPlatform\agy-bridge.token`
    /// - `IWB_AI_BRIDGE_INVEST_PATH` (default `/v1/turn`)
    pub fn from_env() -> Self {
        let endpoint_url = std::env::var("IWB_AI_BRIDGE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_BRIDGE_URL.to_string());

        let invest_path = std::env::var("IWB_AI_BRIDGE_INVEST_PATH")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_INVEST_PATH.to_string());

        let token = resolve_bridge_token();

        Self {
            endpoint_url,
            token,
            invest_path,
            ..Self::default()
        }
    }
}

fn resolve_bridge_token() -> Option<String> {
    for var in ["IWB_AI_BRIDGE_TOKEN", "AGY_BRIDGE_TOKEN"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    let local_app_data = std::env::var("LOCALAPPDATA").ok()?;
    let token_path = PathBuf::from(local_app_data)
        .join("EdannielPlatform")
        .join("agy-bridge.token");
    let contents = std::fs::read_to_string(token_path).ok()?;
    let trimmed = contents.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

#[derive(Debug, Clone)]
pub struct AdroBridgeProvider {
    config: AdroBridgeConfig,
    client: reqwest::Client,
}

impl AdroBridgeProvider {
    pub fn new(config: AdroBridgeConfig) -> Self {
        let timeout = Duration::from_millis(config.timeout_ms.max(1_000));
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .user_agent("InvestingWorkbench/2.0 (Rust)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { config, client }
    }

    pub fn from_env() -> Self {
        Self::new(AdroBridgeConfig::from_env())
    }

    pub fn config(&self) -> &AdroBridgeConfig {
        &self.config
    }

    /// Resolve target route path and validate model + effort combination.
    pub fn resolve_route(&self, model: &str, effort: &str) -> AiResult<(String, String, String)> {
        let model_clean = model.trim();
        let effort_clean = effort.trim().to_ascii_lowercase();
        if CODEX_MODELS.contains(&model_clean) {
            if !CODEX_EFFORTS.contains(&effort_clean.as_str()) {
                return Err(AiError::Configuration(format!(
                    "codex model '{model_clean}' only supports efforts {:?}, got '{effort_clean}'",
                    CODEX_EFFORTS
                )));
            }
            return Ok((
                CODEX_TURN_PATH.to_string(),
                model_clean.to_string(),
                effort_clean,
            ));
        }

        if !AGY_EFFORTS.contains(&effort_clean.as_str()) {
            return Err(AiError::Configuration(format!(
                "agy model '{model_clean}' only supports efforts {:?}, got '{effort_clean}'",
                AGY_EFFORTS
            )));
        }

        let path = if self.config.invest_path.starts_with('/') {
            self.config.invest_path.clone()
        } else {
            format!("/{}", self.config.invest_path)
        };
        Ok((path, model_clean.to_string(), effort_clean))
    }

    /// Probe `GET /health` with Bearer auth. Always returns a clean degraded status if offline.
    pub async fn health_check(&self) -> BridgeHealthStatus {
        let Some(ref token) = self.config.token else {
            return BridgeHealthStatus {
                healthy: false,
                degraded: true,
                endpoint_url: self.config.endpoint_url.clone(),
                provider: self.provider_id().to_string(),
                message: "Bridge token not configured (IWB_AI_BRIDGE_TOKEN / AGY_BRIDGE_TOKEN / agy-bridge.token)".to_string(),
            };
        };

        let url = format!("{}/health", self.config.endpoint_url.trim_end_matches('/'));
        let resp = self
            .client
            .get(&url)
            .timeout(Duration::from_secs(5))
            .bearer_auth(token)
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => BridgeHealthStatus {
                healthy: true,
                degraded: false,
                endpoint_url: self.config.endpoint_url.clone(),
                provider: self.provider_id().to_string(),
                message: "Bridge online and authenticated".to_string(),
            },
            Ok(r) => BridgeHealthStatus {
                healthy: false,
                degraded: true,
                endpoint_url: self.config.endpoint_url.clone(),
                provider: self.provider_id().to_string(),
                message: format!("Bridge returned HTTP {}", r.status().as_u16()),
            },
            Err(err) => BridgeHealthStatus {
                healthy: false,
                degraded: true,
                endpoint_url: self.config.endpoint_url.clone(),
                provider: self.provider_id().to_string(),
                message: format!("Bridge offline or unreachable: {err}"),
            },
        }
    }

    /// Compose the `raw_prompt: true` payload combining `IWB_FINANCE_SYSTEM_PREAMBLE`,
    /// bounded `ActiveStudyContext` (<= 16 KB, redacted), and compact recent message history.
    pub fn compose_raw_prompt(request: &LlmRequest) -> String {
        let mut sections = Vec::new();
        sections.push(IWB_FINANCE_SYSTEM_PREAMBLE.to_string());

        if let Some(ref path) = request.surface_path {
            sections.push(format!("Active Route: {path}"));
        }

        if let Some(ref ctx) = request.study_context {
            let bounded = serialize_bounded_context(ctx, MAX_STUDY_CONTEXT_BYTES);
            sections.push(format!("ActiveStudyContext (JSON):\n{bounded}"));
        }

        // Keep up to the last 8 compact history turns
        let history_slice: &[LlmMessage] = if request.messages.len() > 8 {
            &request.messages[request.messages.len() - 8..]
        } else {
            &request.messages
        };

        let mut convo = String::new();
        for msg in history_slice {
            let role_label = match msg.role {
                LlmRole::System => "System",
                LlmRole::User => "User",
                LlmRole::Assistant => "Assistant",
            };
            convo.push_str(&format!("{role_label}: {}\n", msg.content.trim()));
        }
        sections.push(format!("Conversation:\n{}", convo.trim()));

        sections.join("\n\n")
    }
}

impl LlmProvider for AdroBridgeProvider {
    fn provider_id(&self) -> &str {
        "adro_bridge"
    }

    fn is_available(&self) -> bool {
        !self.config.endpoint_url.trim().is_empty() && self.config.token.is_some()
    }

    fn complete<'a>(
        &'a self,
        request: &'a LlmRequest,
    ) -> Pin<Box<dyn Future<Output = AiResult<LlmResponse>> + Send + 'a>> {
        Box::pin(async move {
            let token = self.config.token.as_deref().ok_or_else(|| {
                AiError::Unavailable("Adro bridge token is not configured".into())
            })?;

            let last_user = request
                .messages
                .iter()
                .rev()
                .find(|m| m.role == LlmRole::User)
                .map(|m| m.content.as_str())
                .unwrap_or("");
            validate_prompt(last_user)?;

            let model_req = request
                .model
                .as_deref()
                .unwrap_or(&self.config.default_model);
            let effort_req = request
                .effort
                .as_deref()
                .unwrap_or(&self.config.default_effort);
            let (route_path, model, effort) = self.resolve_route(model_req, effort_req)?;

            let prompt = Self::compose_raw_prompt(request);
            let timeout_seconds = (self.config.timeout_ms / 1_000).clamp(15, 900);
            let url = format!(
                "{}{}",
                self.config.endpoint_url.trim_end_matches('/'),
                route_path
            );

            let body = serde_json::json!({
                "prompt": prompt,
                "session_id": request.session_id.as_deref().unwrap_or("iwb-default"),
                "model": model,
                "effort": effort,
                "surface_path": request.surface_path.as_deref().unwrap_or("/"),
                "raw_prompt": true,
                "timeout_seconds": timeout_seconds,
            });

            let resp = self
                .client
                .post(&url)
                .bearer_auth(token)
                .json(&body)
                .send()
                .await
                .map_err(|e| AiError::Transport(format!("bridge request failed: {e}")))?;

            if !resp.status().is_success() {
                let status = resp.status().as_u16();
                let err_body = resp.text().await.unwrap_or_default();
                return Err(AiError::Transport(format!(
                    "bridge HTTP {status}: {}",
                    err_body.chars().take(300).collect::<String>()
                )));
            }

            let parsed: BridgeTurnResponse = resp
                .json()
                .await
                .map_err(|e| AiError::InvalidResponse(format!("invalid bridge JSON: {e}")))?;

            let raw_text = parsed.response.trim();
            if raw_text.is_empty() {
                return Err(AiError::InvalidResponse(
                    "bridge returned empty response text".into(),
                ));
            }

            let (cleaned, visuals, warnings) = run_response_guardrails(raw_text);
            let prompt_tokens = parsed.prompt_tokens.unwrap_or(0);
            let completion_tokens = parsed.completion_tokens.unwrap_or(0);

            Ok(LlmResponse {
                provider_id: parsed
                    .provider
                    .unwrap_or_else(|| self.provider_id().to_string()),
                model: parsed.model.unwrap_or(model),
                effort: parsed.effort.or(Some(effort)),
                content: cleaned,
                visuals,
                usage: LlmTokenUsage {
                    prompt_tokens,
                    completion_tokens,
                    total_tokens: prompt_tokens.saturating_add(completion_tokens),
                },
                latency_ms: parsed.latency_ms,
                guardrail_warnings: warnings,
            })
        })
    }
}

#[derive(Deserialize)]
struct BridgeTurnResponse {
    provider: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    response: String,
    prompt_tokens: Option<u32>,
    completion_tokens: Option<u32>,
    latency_ms: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn spawn_mock_bridge(expected_token: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        tokio::spawn(async move {
            for _ in 0..3 {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let mut buf = vec![0u8; 32768];
                let n = stream.read(&mut buf).await.unwrap_or(0);
                let req_text = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_text.lines().next().unwrap_or("");
                let auth_ok = req_text.contains(&format!("authorization: Bearer {expected_token}"))
                    || req_text.contains(&format!("Authorization: Bearer {expected_token}"));

                let (status, body) = if !auth_ok {
                    ("401 Unauthorized", r#"{"error":"invalid_bearer"}"#.to_string())
                } else if first_line.starts_with("GET /health") {
                    (
                        "200 OK",
                        r#"{"status":"ok","provider":"antigravity_cli"}"#.to_string(),
                    )
                } else if first_line.starts_with("POST /v1/turn/codex") {
                    (
                        "200 OK",
                        serde_json::json!({
                            "provider": "codex_cli",
                            "model": "codex-chatgpt",
                            "effort": "medium",
                            "response": "Codex historical simulation summary (educational research only).",
                            "prompt_tokens": 50,
                            "completion_tokens": 25,
                            "latency_ms": 110
                        })
                        .to_string(),
                    )
                } else if first_line.starts_with("POST /v1/turn") {
                    (
                        "200 OK",
                        serde_json::json!({
                            "provider": "antigravity_cli",
                            "model": "gemini-4-neon",
                            "effort": "high",
                            "response": "Historical analysis (educational research only).\n```iwb-visual\n{\"kind\":\"action_chip\",\"label\":\"Open Stress Test\",\"action_id\":\"open_stress_test\"}\n```",
                            "prompt_tokens": 120,
                            "completion_tokens": 45,
                            "latency_ms": 230
                        })
                        .to_string(),
                    )
                } else {
                    ("404 Not Found", r#"{"error":"not_found"}"#.to_string())
                };

                let http = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(http.as_bytes()).await;
            }
        });

        format!("http://{addr}")
    }

    #[test]
    fn debug_impl_redacts_bridge_token() {
        let cfg = AdroBridgeConfig {
            token: Some("top-secret-bridge-token".into()),
            ..AdroBridgeConfig::default()
        };
        let dbg = format!("{cfg:?}");
        assert!(!dbg.contains("top-secret-bridge-token"));
        assert!(dbg.contains("[REDACTED]"));
    }

    #[tokio::test]
    async fn mock_bridge_health_agy_turn_and_codex_turn() {
        let base_url = spawn_mock_bridge("test-token-123").await;
        let provider = AdroBridgeProvider::new(AdroBridgeConfig {
            endpoint_url: base_url,
            token: Some("test-token-123".into()),
            ..AdroBridgeConfig::default()
        });

        let health = provider.health_check().await;
        assert!(health.healthy);
        assert!(!health.degraded);

        // Antigravity CLI turn
        let req = LlmRequest::simple("Summarize BOVA11 vs SELIC");
        let resp = provider.complete(&req).await.expect("agy turn");
        assert_eq!(resp.provider_id, "antigravity_cli");
        assert_eq!(resp.model, "gemini-4-neon");
        assert_eq!(resp.visuals.len(), 1);
        assert_eq!(resp.usage.total_tokens, 165);
        assert!(resp.guardrail_warnings.is_empty());

        // Codex turn
        let mut codex_req = LlmRequest::simple("Review pairs spread");
        codex_req.model = Some("codex-chatgpt".into());
        codex_req.effort = Some("medium".into());
        let codex_resp = provider.complete(&codex_req).await.expect("codex turn");
        assert_eq!(codex_resp.provider_id, "codex_cli");
        assert_eq!(codex_resp.model, "codex-chatgpt");
    }
}

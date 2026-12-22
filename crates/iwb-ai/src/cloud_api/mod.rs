//! Direct cloud HTTP LLM provider for Gemini API (`GEMINI_API_KEY`) and
//! OpenAI API (`OPENAI_API_KEY`) behind the shared `LlmProvider` trait.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::adro_bridge::AdroBridgeProvider;
use crate::error::{AiError, AiResult};
use crate::guardrails::{run_response_guardrails, validate_prompt};
use crate::provider::LlmProvider;
use crate::types::{LlmRequest, LlmResponse, LlmRole, LlmTokenUsage};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudApiKind {
    OpenAi,
    Gemini,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudApiConfig {
    pub kind: CloudApiKind,
    pub base_url: String,
    pub model: String,
    pub api_key_env: String,
    /// Optional explicit API key override (primarily for tests); never logged or serialized.
    #[serde(skip_serializing)]
    pub api_key_override: Option<String>,
    pub timeout_ms: u64,
}

impl fmt::Debug for CloudApiConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CloudApiConfig")
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("api_key_env", &self.api_key_env)
            .field(
                "api_key_override",
                &self.api_key_override.as_ref().map(|_| "[REDACTED]"),
            )
            .field("timeout_ms", &self.timeout_ms)
            .finish()
    }
}

impl Default for CloudApiConfig {
    fn default() -> Self {
        Self::openai()
    }
}

impl CloudApiConfig {
    pub fn openai() -> Self {
        Self {
            kind: CloudApiKind::OpenAi,
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-4o-mini".to_string(),
            api_key_env: "OPENAI_API_KEY".to_string(),
            api_key_override: None,
            timeout_ms: 45_000,
        }
    }

    pub fn gemini() -> Self {
        Self {
            kind: CloudApiKind::Gemini,
            base_url: "https://generativelanguage.googleapis.com".to_string(),
            model: "gemini-2.5-flash".to_string(),
            api_key_env: "GEMINI_API_KEY".to_string(),
            api_key_override: None,
            timeout_ms: 45_000,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CloudApiProvider {
    config: CloudApiConfig,
    client: reqwest::Client,
}

impl CloudApiProvider {
    pub fn new(config: CloudApiConfig) -> Self {
        let timeout = Duration::from_millis(config.timeout_ms.max(1_000));
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .user_agent("InvestingWorkbench/2.0 (Rust)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { config, client }
    }

    pub fn config(&self) -> &CloudApiConfig {
        &self.config
    }

    fn resolve_api_key(&self) -> Option<String> {
        if let Some(ref explicit) = self.config.api_key_override {
            if !explicit.trim().is_empty() {
                return Some(explicit.trim().to_string());
            }
        }
        std::env::var(&self.config.api_key_env)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    async fn complete_openai(
        &self,
        api_key: &str,
        model: &str,
        request: &LlmRequest,
    ) -> AiResult<(String, LlmTokenUsage)> {
        let url = format!("{}/chat/completions", self.config.base_url.trim_end_matches('/'));
        let prompt = AdroBridgeProvider::compose_raw_prompt(request);
        let body = serde_json::json!({
            "model": model,
            "messages": [
                {"role": "user", "content": prompt}
            ],
            "temperature": request.temperature.unwrap_or(0.2),
            "max_tokens": request.max_tokens.unwrap_or(1500),
        });

        let resp = self
            .client
            .post(&url)
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| AiError::Transport(format!("openai request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(AiError::Transport(format!(
                "openai HTTP {}",
                resp.status().as_u16()
            )));
        }

        let parsed: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AiError::InvalidResponse(format!("invalid openai JSON: {e}")))?;
        let text = parsed["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        if text.is_empty() {
            return Err(AiError::InvalidResponse("openai returned empty content".into()));
        }
        let prompt_tokens = parsed["usage"]["prompt_tokens"].as_u64().unwrap_or(0) as u32;
        let completion_tokens = parsed["usage"]["completion_tokens"].as_u64().unwrap_or(0) as u32;
        Ok((
            text,
            LlmTokenUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens.saturating_add(completion_tokens),
            },
        ))
    }

    async fn complete_gemini(
        &self,
        api_key: &str,
        model: &str,
        request: &LlmRequest,
    ) -> AiResult<(String, LlmTokenUsage)> {
        let url = format!(
            "{}/v1beta/models/{}:generateContent",
            self.config.base_url.trim_end_matches('/'),
            model
        );
        let prompt = AdroBridgeProvider::compose_raw_prompt(request);
        let body = serde_json::json!({
            "contents": [
                {
                    "role": "user",
                    "parts": [{"text": prompt}]
                }
            ],
            "generationConfig": {
                "temperature": request.temperature.unwrap_or(0.2),
                "maxOutputTokens": request.max_tokens.unwrap_or(1500)
            }
        });

        let resp = self
            .client
            .post(&url)
            .header("x-goog-api-key", api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| AiError::Transport(format!("gemini request failed: {e}")))?;

        if !resp.status().is_success() {
            return Err(AiError::Transport(format!(
                "gemini HTTP {}",
                resp.status().as_u16()
            )));
        }

        let parsed: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AiError::InvalidResponse(format!("invalid gemini JSON: {e}")))?;
        let text = parsed["candidates"][0]["content"]["parts"][0]["text"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string();
        if text.is_empty() {
            return Err(AiError::InvalidResponse("gemini returned empty content".into()));
        }
        let prompt_tokens = parsed["usageMetadata"]["promptTokenCount"]
            .as_u64()
            .unwrap_or(0) as u32;
        let completion_tokens = parsed["usageMetadata"]["candidatesTokenCount"]
            .as_u64()
            .unwrap_or(0) as u32;
        Ok((
            text,
            LlmTokenUsage {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens.saturating_add(completion_tokens),
            },
        ))
    }
}

impl LlmProvider for CloudApiProvider {
    fn provider_id(&self) -> &str {
        match self.config.kind {
            CloudApiKind::OpenAi => "cloud_openai",
            CloudApiKind::Gemini => "cloud_gemini",
        }
    }

    fn is_available(&self) -> bool {
        self.resolve_api_key().is_some()
    }

    fn complete<'a>(
        &'a self,
        request: &'a LlmRequest,
    ) -> Pin<Box<dyn Future<Output = AiResult<LlmResponse>> + Send + 'a>> {
        Box::pin(async move {
            let api_key = self.resolve_api_key().ok_or_else(|| {
                AiError::Unavailable(format!(
                    "missing cloud API key in env {}",
                    self.config.api_key_env
                ))
            })?;

            let last_user = request
                .messages
                .iter()
                .rev()
                .find(|m| m.role == LlmRole::User)
                .map(|m| m.content.as_str())
                .unwrap_or("");
            validate_prompt(last_user)?;

            let model = request
                .model
                .as_deref()
                .unwrap_or(&self.config.model)
                .to_string();
            let started = Instant::now();

            let (raw_text, usage) = match self.config.kind {
                CloudApiKind::OpenAi => self.complete_openai(&api_key, &model, request).await?,
                CloudApiKind::Gemini => self.complete_gemini(&api_key, &model, request).await?,
            };

            let latency_ms = started.elapsed().as_millis() as u64;
            let (cleaned, visuals, warnings) = run_response_guardrails(&raw_text);

            Ok(LlmResponse {
                provider_id: self.provider_id().to_string(),
                model,
                effort: request.effort.clone(),
                content: cleaned,
                visuals,
                usage,
                latency_ms: Some(latency_ms),
                guardrail_warnings: warnings,
            })
        })
    }
}

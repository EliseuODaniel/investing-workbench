//! Bounded `ActiveStudyContext` builder and serializer with <= 16 KB byte cap
//! and deterministic secret redaction.

use std::sync::OnceLock;

use regex::Regex;

use iwb_domain::common::{DateRange, WarningItem};

use crate::types::ActiveStudyContext;

/// Strict maximum serialized size for `ActiveStudyContext` (16 KiB).
pub const MAX_STUDY_CONTEXT_BYTES: usize = 16 * 1024;

#[derive(Debug, Clone, Default)]
pub struct ActiveStudyContextBuilder {
    ctx: ActiveStudyContext,
}

impl ActiveStudyContextBuilder {
    pub fn new(study_kind: impl Into<String>) -> Self {
        Self {
            ctx: ActiveStudyContext {
                study_kind: study_kind.into(),
                ..ActiveStudyContext::default()
            },
        }
    }

    pub fn study_id(mut self, id: impl Into<String>) -> Self {
        self.ctx.study_id = Some(id.into());
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.ctx.title = Some(title.into());
        self
    }

    pub fn surface_path(mut self, path: impl Into<String>) -> Self {
        self.ctx.surface_path = Some(path.into());
        self
    }

    pub fn active_preset(mut self, preset: impl Into<String>) -> Self {
        self.ctx.active_preset = Some(preset.into());
        self
    }

    pub fn readiness_badge(mut self, badge: impl Into<String>) -> Self {
        self.ctx.readiness_badge = Some(badge.into());
        self
    }

    pub fn assets(mut self, asset_ids: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.ctx.asset_ids = asset_ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn date_range(mut self, range: DateRange) -> Self {
        self.ctx.date_range = Some(range);
        self
    }

    pub fn metric(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.ctx.metrics.insert(key.into(), value);
        self
    }

    pub fn warning(mut self, warning: WarningItem) -> Self {
        self.ctx.warnings.push(warning);
        self
    }

    pub fn build(self) -> ActiveStudyContext {
        redact_study_context(&self.ctx)
    }
}

/// Redact common API keys, bearer tokens, and secret assignments from arbitrary text.
pub fn redact_secrets(input: &str) -> String {
    static PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        vec![
            (
                Regex::new(r"(?i)bearer\s+[A-Za-z0-9._\-~+/=]{8,}").unwrap(),
                "Bearer [REDACTED]",
            ),
            (
                Regex::new(r"\bsk-[A-Za-z0-9_\-]{12,}\b").unwrap(),
                "[REDACTED_OPENAI_KEY]",
            ),
            (
                Regex::new(r"\bAIza[0-9A-Za-z_\-]{20,}\b").unwrap(),
                "[REDACTED_GEMINI_KEY]",
            ),
            (
                Regex::new(r"\bgh[pousr]_[A-Za-z0-9]{16,}\b").unwrap(),
                "[REDACTED_GH_TOKEN]",
            ),
            (
                Regex::new(r"(?i)(api[_-]?key|token|secret|password)\s*[:=]\s*[^\s,;'\x22]{6,}")
                    .unwrap(),
                "$1=[REDACTED]",
            ),
        ]
    });

    let mut out = input.to_string();
    for (re, replacement) in patterns {
        out = re.replace_all(&out, *replacement).into_owned();
    }
    out
}

fn redact_json_value(val: &serde_json::Value) -> serde_json::Value {
    match val {
        serde_json::Value::String(s) => serde_json::Value::String(redact_secrets(s)),
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(redact_json_value).collect())
        }
        serde_json::Value::Object(map) => {
            let mut next = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                let lower = k.to_ascii_lowercase();
                if lower.contains("token")
                    || lower.contains("secret")
                    || lower.contains("api_key")
                    || lower.contains("password")
                {
                    next.insert(k.clone(), serde_json::Value::String("[REDACTED]".into()));
                } else {
                    next.insert(k.clone(), redact_json_value(v));
                }
            }
            serde_json::Value::Object(next)
        }
        other => other.clone(),
    }
}

/// Return a secret-redacted copy of an `ActiveStudyContext`.
pub fn redact_study_context(ctx: &ActiveStudyContext) -> ActiveStudyContext {
    let mut clean = ctx.clone();
    clean.title = clean.title.map(|s| redact_secrets(&s));
    clean.surface_path = clean.surface_path.map(|s| redact_secrets(&s));
    clean.active_preset = clean.active_preset.map(|s| redact_secrets(&s));
    clean.readiness_badge = clean.readiness_badge.map(|s| redact_secrets(&s));
    clean.metrics = clean
        .metrics
        .into_iter()
        .map(|(k, v)| (k, redact_json_value(&v)))
        .collect();
    clean.warnings = clean
        .warnings
        .into_iter()
        .map(|mut w| {
            w.message = redact_secrets(&w.message);
            w
        })
        .collect();
    clean
}

/// Serialize an `ActiveStudyContext` to JSON strictly bounded to `max_bytes` (<= 16 KB by default),
/// always producing valid redacted JSON.
pub fn serialize_bounded_context(ctx: &ActiveStudyContext, max_bytes: usize) -> String {
    let cap = max_bytes.clamp(256, MAX_STUDY_CONTEXT_BYTES);
    let mut clean = redact_study_context(ctx);

    if let Ok(json) = serde_json::to_string(&clean) {
        if json.len() <= cap {
            return json;
        }
    }

    // Progressively shed lower-priority fields to stay strictly within cap while remaining valid JSON.
    while clean.warnings.len() > 3 {
        clean.warnings.pop();
        if let Ok(json) = serde_json::to_string(&clean) {
            if json.len() <= cap {
                return json;
            }
        }
    }

    while !clean.metrics.is_empty() {
        if let Some(last_key) = clean.metrics.keys().next_back().cloned() {
            clean.metrics.remove(&last_key);
        }
        if let Ok(json) = serde_json::to_string(&clean) {
            if json.len() <= cap {
                return json;
            }
        }
    }

    clean.warnings.clear();
    if clean.asset_ids.len() > 20 {
        clean.asset_ids.truncate(20);
    }
    if let Some(ref mut title) = clean.title {
        if title.len() > 120 {
            title.truncate(120);
        }
    }

    let final_json = serde_json::to_string(&clean).unwrap_or_else(|_| "{}".to_string());
    if final_json.len() <= cap {
        final_json
    } else {
        serde_json::json!({
            "study_kind": clean.study_kind,
            "surface_path": clean.surface_path,
            "truncated": true
        })
        .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iwb_domain::common::WarningSeverity;

    #[test]
    fn redacts_secrets_and_enforces_16kb_cap() {
        let mut builder = ActiveStudyContextBuilder::new("comparison")
            .surface_path("/investments")
            .active_preset("br_core_etfs")
            .readiness_badge("ready")
            .title("Study with Bearer supersecret12345678 and sk-proj-abcdefghijklmnop")
            .assets(["BOVA11", "IVVB11", "SELIC"])
            .warning(WarningItem {
                code: "TEST".into(),
                severity: WarningSeverity::Warning,
                message: "api_key=AIzaSyDummyKeyValue123456789012345".into(),
            });

        for i in 0..300 {
            builder = builder.metric(
                format!("metric_{i:03}"),
                serde_json::Value::String("x".repeat(120)),
            );
        }

        let ctx = builder.build();
        let json = serialize_bounded_context(&ctx, MAX_STUDY_CONTEXT_BYTES);
        assert!(json.len() <= MAX_STUDY_CONTEXT_BYTES);
        assert!(!json.contains("supersecret12345678"));
        assert!(!json.contains("sk-proj-abcdefghijklmnop"));
        assert!(!json.contains("AIzaSyDummyKeyValue123456789012345"));
        let _: serde_json::Value = serde_json::from_str(&json).expect("must remain valid json");
    }
}

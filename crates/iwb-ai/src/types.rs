use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use iwb_domain::common::{DateRange, WarningItem};

/// Snapshot of the user's active study passed to the AI assistant for grounded answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ActiveStudyContext {
    pub study_kind: String,
    pub study_id: Option<String>,
    pub title: Option<String>,
    #[serde(default)]
    pub surface_path: Option<String>,
    #[serde(default)]
    pub active_preset: Option<String>,
    #[serde(default)]
    pub readiness_badge: Option<String>,
    pub asset_ids: Vec<String>,
    pub date_range: Option<DateRange>,
    pub metrics: BTreeMap<String, serde_json::Value>,
    pub warnings: Vec<WarningItem>,
}

impl Default for ActiveStudyContext {
    fn default() -> Self {
        Self {
            study_kind: "general".to_string(),
            study_id: None,
            title: None,
            surface_path: None,
            active_preset: None,
            readiness_badge: None,
            asset_ids: Vec::new(),
            date_range: None,
            metrics: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct VisualMetricItem {
    pub label: String,
    pub value: String,
    pub delta: Option<String>,
    pub tone: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct VisualStepItem {
    pub title: String,
    pub detail: String,
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct VisualComparisonRow {
    pub label: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct VisualBarItem {
    pub label: String,
    pub value: f64,
    pub formatted: Option<String>,
}

/// Structured visual card specifications emitted by the assistant UI layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IwbVisualSpec {
    Metrics {
        title: String,
        items: Vec<VisualMetricItem>,
    },
    Steps {
        title: String,
        steps: Vec<VisualStepItem>,
    },
    Comparison {
        title: String,
        columns: Vec<String>,
        rows: Vec<VisualComparisonRow>,
    },
    Bars {
        title: String,
        unit: Option<String>,
        bars: Vec<VisualBarItem>,
    },
    ActionChip {
        label: String,
        action_id: String,
        payload: Option<serde_json::Value>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum LlmRole {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LlmMessage {
    pub role: LlmRole,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LlmRequest {
    pub messages: Vec<LlmMessage>,
    pub study_context: Option<ActiveStudyContext>,
    pub max_tokens: Option<u32>,
    pub temperature: Option<f32>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub surface_path: Option<String>,
}

impl LlmRequest {
    pub fn simple(user_prompt: impl Into<String>) -> Self {
        Self {
            messages: vec![LlmMessage {
                role: LlmRole::User,
                content: user_prompt.into(),
            }],
            study_context: None,
            max_tokens: None,
            temperature: None,
            model: None,
            effort: None,
            session_id: None,
            surface_path: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct LlmTokenUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct LlmResponse {
    pub provider_id: String,
    pub model: String,
    #[serde(default)]
    pub effort: Option<String>,
    pub content: String,
    pub visuals: Vec<IwbVisualSpec>,
    pub usage: LlmTokenUsage,
    #[serde(default)]
    pub latency_ms: Option<u64>,
    #[serde(default)]
    pub guardrail_warnings: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_spec_variants_serialize_with_snake_case_kind() {
        let specs = vec![
            IwbVisualSpec::Metrics {
                title: "Summary".into(),
                items: vec![VisualMetricItem {
                    label: "CAGR".into(),
                    value: "11.4%".into(),
                    delta: None,
                    tone: Some("positive".into()),
                }],
            },
            IwbVisualSpec::Steps {
                title: "Checklist".into(),
                steps: vec![VisualStepItem {
                    title: "Inspect drawdown".into(),
                    detail: "Check peak-to-trough".into(),
                    status: Some("ready".into()),
                }],
            },
            IwbVisualSpec::Comparison {
                title: "Assets".into(),
                columns: vec!["Asset".into(), "Return".into()],
                rows: vec![VisualComparisonRow {
                    label: "BOVA11".into(),
                    values: vec!["BOVA11".into(), "12.0%".into()],
                }],
            },
            IwbVisualSpec::Bars {
                title: "Weights".into(),
                unit: Some("%".into()),
                bars: vec![VisualBarItem {
                    label: "SELIC".into(),
                    value: 60.0,
                    formatted: Some("60%".into()),
                }],
            },
            IwbVisualSpec::ActionChip {
                label: "Run Monte Carlo".into(),
                action_id: "run_montecarlo".into(),
                payload: None,
            },
        ];

        let json = serde_json::to_string(&specs).expect("serialize");
        assert!(json.contains(r#""kind":"metrics""#));
        assert!(json.contains(r#""kind":"steps""#));
        assert!(json.contains(r#""kind":"comparison""#));
        assert!(json.contains(r#""kind":"bars""#));
        assert!(json.contains(r#""kind":"action_chip""#));
        let roundtrip: Vec<IwbVisualSpec> = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(roundtrip, specs);
    }
}

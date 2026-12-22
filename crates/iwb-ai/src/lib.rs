//! AI assistant orchestration, `LlmProvider` abstraction, bounded active study context,
//! structured visual specs, Adro Diamond bridge & Cloud API adapters, and deterministic guardrails
//! for Investing Workbench v2.

pub mod adro_bridge;
pub mod cloud_api;
pub mod context;
pub mod error;
pub mod guardrails;
pub mod provider;
pub mod types;

pub use adro_bridge::{
    AdroBridgeConfig, AdroBridgeProvider, BridgeHealthStatus, IWB_FINANCE_SYSTEM_PREAMBLE,
};
pub use cloud_api::{CloudApiConfig, CloudApiKind, CloudApiProvider};
pub use context::{
    redact_secrets, redact_study_context, serialize_bounded_context, ActiveStudyContextBuilder,
    MAX_STUDY_CONTEXT_BYTES,
};
pub use error::{AiError, AiResult};
pub use guardrails::{
    extract_and_validate_visuals, run_response_guardrails, validate_portfolio_math,
    validate_prompt, validate_response, GuardrailVerdict, PortfolioGuardrailReport,
    PortfolioWeightItem, VisualParseResult, ALLOWED_ACTION_IDS, DEFAULT_RESEARCH_DISCLAIMER,
};
pub use provider::LlmProvider;
pub use types::{
    ActiveStudyContext, IwbVisualSpec, LlmMessage, LlmRequest, LlmResponse, LlmRole,
    LlmTokenUsage, VisualBarItem, VisualComparisonRow, VisualMetricItem, VisualStepItem,
};

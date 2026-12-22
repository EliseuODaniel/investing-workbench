use std::fmt;

/// Error returned by AI provider adapters or guardrail checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AiError {
    Unavailable(String),
    Configuration(String),
    Transport(String),
    GuardrailBlocked(String),
    InvalidResponse(String),
}

impl fmt::Display for AiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(msg) => write!(f, "provider unavailable: {msg}"),
            Self::Configuration(msg) => write!(f, "configuration error: {msg}"),
            Self::Transport(msg) => write!(f, "transport error: {msg}"),
            Self::GuardrailBlocked(msg) => write!(f, "guardrail blocked: {msg}"),
            Self::InvalidResponse(msg) => write!(f, "invalid provider response: {msg}"),
        }
    }
}

impl std::error::Error for AiError {}

pub type AiResult<T> = Result<T, AiError>;

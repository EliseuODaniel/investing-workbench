use std::future::Future;
use std::pin::Pin;

use crate::error::AiResult;
use crate::types::{LlmRequest, LlmResponse};

/// Object-safe async LLM provider contract.
pub trait LlmProvider: Send + Sync {
    fn provider_id(&self) -> &str;

    fn is_available(&self) -> bool;

    fn complete<'a>(
        &'a self,
        request: &'a LlmRequest,
    ) -> Pin<Box<dyn Future<Output = AiResult<LlmResponse>> + Send + 'a>>;
}

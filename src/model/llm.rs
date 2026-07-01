use std::pin::Pin;

use futures_util::Stream;
use serde_json::Value;

use crate::{content::Content, tool::ToolDeclaration};

use super::GenerateContentConfig;

pub type LlmResponseStream<'a> = Box<dyn Iterator<Item = crate::Result<LlmResponse>> + 'a>;
pub type AsyncLlmResponseStream<'a> =
    Pin<Box<dyn Stream<Item = crate::Result<LlmResponse>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq)]
pub struct LlmRequest {
    pub model: String,
    pub system_prompt: Option<String>,
    pub contents: Vec<Content>,
    pub tools: Vec<ToolDeclaration>,
    pub generate_content_config: Option<GenerateContentConfig>,
    pub output_schema: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmResponse {
    pub content: Option<Content>,
    pub partial: bool,
    pub usage: Option<ModelUsage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}

pub fn llm_response_stream_from_result(
    result: crate::Result<LlmResponse>,
) -> LlmResponseStream<'static> {
    match result {
        Ok(response) => Box::new(std::iter::once(Ok(response))),
        Err(err) => Box::new(std::iter::once(Err(err))),
    }
}

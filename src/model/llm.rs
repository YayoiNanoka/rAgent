use crate::{content::Content, tool::ToolDeclaration};

pub type LlmResponseStream<'a> = Box<dyn Iterator<Item = crate::Result<LlmResponse>> + 'a>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmRequest {
    pub model: String,
    pub system_prompt: Option<String>,
    pub contents: Vec<Content>,
    pub tools: Vec<ToolDeclaration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmResponse {
    pub content: Option<Content>,
    pub partial: bool,
}

pub fn llm_response_stream_from_result(
    result: crate::Result<LlmResponse>,
) -> LlmResponseStream<'static> {
    match result {
        Ok(response) => Box::new(std::iter::once(Ok(response))),
        Err(err) => Box::new(std::iter::once(Err(err))),
    }
}

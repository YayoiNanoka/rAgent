use crate::{content::Content, tool::ToolDeclaration};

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

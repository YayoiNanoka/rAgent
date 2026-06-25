use super::{ToolCall, ToolResponse};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    ToolCall(ToolCall),
    ToolResponse(ToolResponse),
}

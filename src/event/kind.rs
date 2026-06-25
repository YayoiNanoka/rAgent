#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    UserMessage,
    ModelToolCall,
    ToolResponse,
    ModelResponse,
    Unknown,
}

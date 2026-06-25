use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResponse {
    pub call_id: String,
    pub name: String,
    pub result: Value,
}

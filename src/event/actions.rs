use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventActions {
    pub state_delta: Map<String, Value>,
    pub transfer_to_agent: Option<String>,
    pub skip_summarization: bool,
}

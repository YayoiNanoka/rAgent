use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::tool::ToolConfirmation;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EventActions {
    pub state_delta: Map<String, Value>,
    pub artifact_delta: HashMap<String, i64>,
    pub requested_tool_confirmations: HashMap<String, ToolConfirmation>,
    pub long_running_tool_ids: Vec<String>,
    pub transfer_to_agent: Option<String>,
    pub skip_summarization: bool,
}

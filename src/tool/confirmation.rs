use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::content::ToolCall;

pub const REQUEST_CONFIRMATION_TOOL_NAME: &str = "adk_request_confirmation";
pub const CONFIRMATION_REQUIRED_MESSAGE: &str = "tool confirmation required";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolConfirmation {
    pub hint: String,
    pub confirmed: Option<bool>,
    pub payload: Value,
}

impl ToolConfirmation {
    pub fn pending(hint: impl Into<String>, payload: Value) -> Self {
        Self {
            hint: hint.into(),
            confirmed: None,
            payload,
        }
    }

    pub fn resolved(mut self, confirmed: bool) -> Self {
        self.confirmed = Some(confirmed);
        self
    }
}

pub fn confirmation_request_args(
    confirmation: &ToolConfirmation,
    original_tool_call: &ToolCall,
) -> Value {
    json!({
        "tool_confirmation": confirmation,
        "original_tool_call": {
            "id": original_tool_call.id,
            "name": original_tool_call.name,
            "args": original_tool_call.args,
        }
    })
}

pub fn original_tool_call_from_confirmation_args(args: &Value) -> Option<ToolCall> {
    let original = args.get("original_tool_call")?;
    Some(ToolCall {
        id: original.get("id")?.as_str()?.to_string(),
        name: original.get("name")?.as_str()?.to_string(),
        args: original.get("args").cloned().unwrap_or(Value::Null),
    })
}

pub fn tool_confirmation_from_request_args(args: &Value) -> Option<ToolConfirmation> {
    serde_json::from_value(args.get("tool_confirmation")?.clone()).ok()
}

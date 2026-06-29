use serde_json::{Value, json};

use crate::{Error, Result};

use super::{Tool, ToolContext};

pub const TRANSFER_TO_AGENT_TOOL_NAME: &str = "transfer_to_agent";

pub struct TransferToAgentTool {
    supported_agents: Vec<String>,
    input_schema: Value,
}

impl TransferToAgentTool {
    pub fn new(supported_agents: Vec<String>) -> Self {
        Self {
            input_schema: json!({
                "type": "object",
                "required": ["agent_name"],
                "properties": {
                    "agent_name": {
                        "type": "string",
                        "description": "The agent name to transfer to.",
                        "enum": supported_agents.clone(),
                    }
                }
            }),
            supported_agents,
        }
    }
}

impl Tool for TransferToAgentTool {
    fn name(&self) -> &str {
        TRANSFER_TO_AGENT_TOOL_NAME
    }

    fn description(&self) -> &str {
        "Transfer the question to another agent."
    }

    fn input_schema(&self) -> Option<&Value> {
        Some(&self.input_schema)
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        let agent_name = args
            .get("agent_name")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::msg("missing transfer target agent_name"))?;

        if !self.supported_agents.iter().any(|name| name == agent_name) {
            return Err(Error::msg(format!(
                "unsupported transfer target: {agent_name}"
            )));
        }

        ctx.actions.transfer_to_agent = Some(agent_name.to_string());
        Ok(json!({}))
    }
}

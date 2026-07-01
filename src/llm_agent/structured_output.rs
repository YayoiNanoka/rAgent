use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

use crate::{
    Result,
    content::{Content, Part, Role},
    event::{Event, EventActions},
    tool::{Tool, ToolContext, schema::validate_output_schema},
};

pub(crate) const SET_MODEL_RESPONSE_TOOL_NAME: &str = "set_model_response";

pub(crate) const SET_MODEL_RESPONSE_INSTRUCTION: &str = "IMPORTANT: You have access to other \
tools, but you must provide your final response using the set_model_response tool with the \
required structured format. After using any other tools needed to complete the task, always call \
set_model_response with your final answer in the specified schema format.";

static NEXT_STRUCTURED_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) struct SetModelResponseTool {
    schema: Value,
}

impl SetModelResponseTool {
    pub(crate) fn new(schema: Value) -> Self {
        Self { schema }
    }
}

impl Tool for SetModelResponseTool {
    fn name(&self) -> &str {
        SET_MODEL_RESPONSE_TOOL_NAME
    }

    fn description(&self) -> &str {
        "Set the final structured model response using the required output schema."
    }

    fn input_schema(&self) -> Option<&Value> {
        Some(&self.schema)
    }

    fn output_schema(&self) -> Option<&Value> {
        Some(&self.schema)
    }

    fn run(&self, _ctx: &mut ToolContext, args: Value) -> Result<Value> {
        validate_output_schema(Some(&self.schema), &args)?;
        Ok(args)
    }
}

pub(crate) fn structured_final_event(
    invocation_id: &str,
    branch: Option<String>,
    agent_name: &str,
    output: Value,
    output_key: Option<&str>,
) -> Result<Event> {
    validate_output_schema(None, &output)?;
    let response = serde_json::to_string(&output).map_err(|err| {
        crate::Error::msg(format!("failed to serialize structured output: {err}"))
    })?;
    let mut actions = EventActions::default();
    if let Some(output_key) = output_key {
        actions.state_delta.insert(output_key.to_string(), output);
    }

    Ok(Event {
        id: format!(
            "llm-event-{}",
            NEXT_STRUCTURED_ID.fetch_add(1, Ordering::Relaxed)
        ),
        invocation_id: invocation_id.to_string(),
        branch,
        author: agent_name.to_string(),
        timestamp: std::time::SystemTime::now(),
        content: Some(Content {
            role: Role::Model,
            parts: vec![Part::Text(response)],
        }),
        actions,
        partial: false,
    })
}

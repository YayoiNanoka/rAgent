use serde_json::{Value, json};

use crate::{Result, tool::ToolContext};

use super::Tool;

pub const EXIT_LOOP_TOOL_NAME: &str = "exit_loop";

pub struct ExitLoopTool;

impl ExitLoopTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ExitLoopTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for ExitLoopTool {
    fn name(&self) -> &str {
        EXIT_LOOP_TOOL_NAME
    }

    fn description(&self) -> &str {
        "Stops the current LLM tool loop and returns control to the runner."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        ctx.actions.skip_summarization = true;
        Ok(json!({
            "status": "exiting",
            "reason": args.get("reason").cloned().unwrap_or(Value::Null)
        }))
    }
}

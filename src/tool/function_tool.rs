use std::{
    any::Any,
    panic::{AssertUnwindSafe, catch_unwind},
};

use serde_json::Value;

use crate::{Error, Result};

use super::{
    Tool, ToolConfirmation, ToolContext,
    schema::{normalize_tool_result, validate_input_schema},
};

pub struct FunctionTool<F> {
    name: String,
    description: String,
    input_schema: Option<Value>,
    output_schema: Option<Value>,
    confirmation_hint: Option<String>,
    long_running: bool,
    handler: F,
}

impl<F> FunctionTool<F>
where
    F: Fn(&mut ToolContext, Value) -> Result<Value> + Send + Sync,
{
    pub fn new(name: impl Into<String>, description: impl Into<String>, handler: F) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            input_schema: None,
            output_schema: None,
            confirmation_hint: None,
            long_running: false,
            handler,
        }
    }

    pub fn with_input_schema(mut self, schema: Value) -> Self {
        self.input_schema = Some(schema);
        self
    }

    pub fn with_output_schema(mut self, schema: Value) -> Self {
        self.output_schema = Some(schema);
        self
    }

    pub fn with_confirmation(mut self, hint: impl Into<String>) -> Self {
        self.confirmation_hint = Some(hint.into());
        self
    }

    pub fn with_long_running(mut self) -> Self {
        self.long_running = true;
        self
    }
}

impl<F> Tool for FunctionTool<F>
where
    F: Fn(&mut ToolContext, Value) -> Result<Value> + Send + Sync,
{
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn input_schema(&self) -> Option<&Value> {
        self.input_schema.as_ref()
    }

    fn output_schema(&self) -> Option<&Value> {
        self.output_schema.as_ref()
    }

    fn is_long_running(&self) -> bool {
        self.long_running
    }

    fn confirmation(&self, args: &Value) -> Option<ToolConfirmation> {
        self.confirmation_hint
            .as_ref()
            .map(|hint| ToolConfirmation::pending(hint.clone(), args.clone()))
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        validate_input_schema(self.input_schema(), &args)?;

        if let Some(hint) = &self.confirmation_hint {
            if ctx
                .confirmation
                .as_ref()
                .and_then(|confirmation| confirmation.confirmed)
                != Some(true)
            {
                ctx.request_confirmation(hint.clone(), args.clone())?;
            }
        }

        let result =
            catch_unwind(AssertUnwindSafe(|| (self.handler)(ctx, args))).map_err(|payload| {
                Error::msg(format!("tool panicked: {}", panic_message(payload)))
            })??;

        Ok(normalize_tool_result(result))
    }
}

fn panic_message(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }

    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }

    "unknown panic payload".to_string()
}

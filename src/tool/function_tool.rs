use std::{
    any::Any,
    panic::{AssertUnwindSafe, catch_unwind},
};

use serde_json::Value;

use crate::{Error, Result};

use super::{
    Tool, ToolContext,
    schema::{normalize_tool_result, validate_input_schema},
};

pub struct FunctionTool<F> {
    name: String,
    description: String,
    input_schema: Option<Value>,
    output_schema: Option<Value>,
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

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        validate_input_schema(self.input_schema(), &args)?;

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

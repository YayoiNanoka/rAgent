use std::sync::Arc;

use serde_json::Value;

use crate::Result;

use super::{ToolConfirmation, ToolContext};

pub trait Tool: Send + Sync {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn input_schema(&self) -> Option<&Value>;

    fn output_schema(&self) -> Option<&Value> {
        None
    }

    fn is_long_running(&self) -> bool {
        false
    }

    fn confirmation(&self, _args: &Value) -> Option<ToolConfirmation> {
        None
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value>;
}

pub trait IntoToolArc {
    fn into_tool_arc(self) -> Arc<dyn Tool>;
}

impl IntoToolArc for Arc<dyn Tool> {
    fn into_tool_arc(self) -> Arc<dyn Tool> {
        self
    }
}

impl<T> IntoToolArc for Arc<T>
where
    T: Tool + 'static,
{
    fn into_tool_arc(self) -> Arc<dyn Tool> {
        self
    }
}

impl IntoToolArc for Box<dyn Tool> {
    fn into_tool_arc(self) -> Arc<dyn Tool> {
        Arc::from(self)
    }
}

impl<T> IntoToolArc for Box<T>
where
    T: Tool + 'static,
{
    fn into_tool_arc(self) -> Arc<dyn Tool> {
        Arc::new(*self)
    }
}

use serde_json::Value;

use crate::Result;

use super::ToolContext;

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

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value>;
}

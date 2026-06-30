use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

use crate::{
    Result,
    content::Part,
    tool::{Tool, ToolContext},
};

pub struct LoadMemoryTool;

impl LoadMemoryTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LoadMemoryTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for LoadMemoryTool {
    fn name(&self) -> &str {
        "load_memory"
    }

    fn description(&self) -> &str {
        "Searches long-term memory for information relevant to a query."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        let query = args
            .get("query")
            .and_then(Value::as_str)
            .ok_or_else(|| crate::Error::msg("missing required parameter: query"))?;
        let memories = ctx.search_memory(query)?;
        let memories = memories
            .into_iter()
            .map(|memory| {
                json!({
                    "id": memory.id,
                    "author": memory.author,
                    "text": text_from_content(&memory.content),
                    "timestamp": memory
                        .timestamp
                        .duration_since(UNIX_EPOCH)
                        .map(|duration| duration.as_secs())
                        .unwrap_or_default(),
                })
            })
            .collect::<Vec<_>>();

        Ok(json!({ "memories": memories }))
    }
}

fn text_from_content(content: &crate::content::Content) -> String {
    content
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

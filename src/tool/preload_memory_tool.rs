use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::{
    Result,
    content::{Content, Part},
    memory::MemoryEntry,
    model::LlmRequest,
};

use super::{Tool, ToolContext};

pub const PRELOAD_MEMORY_TOOL_NAME: &str = "preload_memory";

const PRELOAD_INSTRUCTIONS: &str = "The following content is from your previous conversations \
with the user.\nThey may be useful for answering the user's current query.\n\
<PAST_CONVERSATIONS>\n{memories}\n</PAST_CONVERSATIONS>";

pub struct PreloadMemoryTool;

impl PreloadMemoryTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PreloadMemoryTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for PreloadMemoryTool {
    fn name(&self) -> &str {
        PRELOAD_MEMORY_TOOL_NAME
    }

    fn description(&self) -> &str {
        "Preloads relevant long-term memory for the current user."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn is_model_visible(&self) -> bool {
        false
    }

    fn process_request(&self, ctx: &mut ToolContext, request: &mut LlmRequest) -> Result<()> {
        let Some(query) = latest_user_query(&ctx.session_snapshot) else {
            return Ok(());
        };
        let memories = ctx.search_memory(query)?;
        if memories.is_empty() {
            return Ok(());
        }

        let text = format_memories(memories);
        if text.is_empty() {
            return Ok(());
        }

        append_system_prompt(
            request,
            &PRELOAD_INSTRUCTIONS.replace("{memories}", text.as_str()),
        );
        Ok(())
    }

    fn run(&self, _ctx: &mut ToolContext, _args: Value) -> Result<Value> {
        Err(crate::Error::msg(
            "preload_memory is a request processor and cannot be called by the model",
        ))
    }
}

fn append_system_prompt(request: &mut LlmRequest, instruction: &str) {
    match &mut request.system_prompt {
        Some(prompt) if !prompt.is_empty() => {
            prompt.push_str("\n\n");
            prompt.push_str(instruction);
        }
        _ => request.system_prompt = Some(instruction.to_string()),
    }
}

fn latest_user_query(session: &crate::session::Session) -> Option<&str> {
    session
        .events
        .iter()
        .rev()
        .find(|event| event.author == "user")
        .and_then(|event| event.content.as_ref())
        .and_then(first_text)
}

fn first_text(content: &Content) -> Option<&str> {
    content.parts.iter().find_map(|part| match part {
        Part::Text(text) if !text.is_empty() => Some(text.as_str()),
        _ => None,
    })
}

fn format_memories(memories: Vec<MemoryEntry>) -> String {
    memories
        .into_iter()
        .filter_map(|memory| {
            let text = text_from_content(&memory.content);
            if text.is_empty() {
                return None;
            }

            let mut lines = Vec::new();
            if let Ok(duration) = memory.timestamp.duration_since(UNIX_EPOCH) {
                lines.push(format!("Time: {}", duration.as_secs()));
            }
            if memory.author.is_empty() {
                lines.push(text);
            } else {
                lines.push(format!("{}: {}", memory.author, text));
            }
            Some(lines.join("\n"))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn text_from_content(content: &Content) -> String {
    content
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Text(text) if !text.is_empty() => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

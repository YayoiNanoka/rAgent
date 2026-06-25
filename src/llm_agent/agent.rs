use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use crate::{
    Error, Result,
    agent::{Agent, InvocationContext},
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::{Event, EventActions},
    model::{LlmRequest, Model},
    session::Session,
    tool::{Tool, ToolContext, ToolDeclaration},
};

use super::{IncludeContents, LlmAgentConfig};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct LlmAgent {
    name: String,
    description: String,
    system_prompt: String,
    model: Box<dyn Model>,
    tools: Vec<Box<dyn Tool>>,
    max_steps: usize,
    include_contents: IncludeContents,
}

impl LlmAgent {
    pub fn new(config: LlmAgentConfig) -> Self {
        Self {
            name: config.name,
            description: config.description,
            system_prompt: config.system_prompt,
            model: config.model,
            tools: config.tools,
            max_steps: config.max_steps,
            include_contents: config.include_contents,
        }
    }

    fn build_request(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
    ) -> Result<LlmRequest> {
        Ok(LlmRequest {
            model: self.model.name().to_string(),
            system_prompt: self.render_system_prompt(session_snapshot)?,
            contents: self.build_contents(ctx, session_snapshot),
            tools: self.tool_declarations(),
        })
    }

    fn build_contents(&self, ctx: &InvocationContext, session_snapshot: &Session) -> Vec<Content> {
        session_snapshot
            .events
            .iter()
            .filter(|event| !event.partial)
            .filter(|event| match self.include_contents {
                IncludeContents::Default => true,
                IncludeContents::None => event.invocation_id == ctx.invocation_id,
            })
            .filter_map(|event| event.content.clone())
            .collect()
    }

    fn render_system_prompt(&self, session_snapshot: &Session) -> Result<Option<String>> {
        if self.system_prompt.is_empty() {
            return Ok(None);
        }

        Ok(Some(render_state_template(
            &self.system_prompt,
            session_snapshot,
        )?))
    }

    fn tool_declarations(&self) -> Vec<ToolDeclaration> {
        self.tools
            .iter()
            .map(|tool| ToolDeclaration {
                name: tool.name().to_string(),
                description: tool.description().to_string(),
                input_schema: tool.input_schema().cloned(),
            })
            .collect()
    }

    fn tool_for_name(&self, name: &str) -> Option<&dyn Tool> {
        self.tools
            .iter()
            .find(|tool| tool.name() == name)
            .map(|tool| tool.as_ref())
    }
}

impl Agent for LlmAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>> {
        let max_steps = self.max_steps.max(1);
        let mut session_snapshot = ctx.session_snapshot.clone();
        let mut events = Vec::new();

        for _ in 0..max_steps {
            let request = self.build_request(&ctx, &session_snapshot)?;
            let response = self.model.generate(request)?;
            let model_event = Event {
                id: next_id("llm-event"),
                invocation_id: ctx.invocation_id.clone(),
                author: self.name.clone(),
                timestamp: SystemTime::now(),
                content: response.content,
                actions: EventActions::default(),
                partial: response.partial,
            };

            let tool_calls = tool_calls_from_event(&model_event);
            session_snapshot.events.push(model_event.clone());
            events.push(model_event);

            if tool_calls.is_empty() {
                return Ok(events);
            }

            for tool_call in tool_calls {
                let tool = self
                    .tool_for_name(&tool_call.name)
                    .ok_or_else(|| Error::msg(format!("tool not found: {}", tool_call.name)))?;
                let mut tool_ctx = ToolContext {
                    invocation_id: ctx.invocation_id.clone(),
                    session_snapshot: session_snapshot.clone(),
                    actions: EventActions::default(),
                };
                let result = tool.run(&mut tool_ctx, tool_call.args.clone())?;
                let actions = tool_ctx.actions;
                let state_delta = actions.state_delta.clone();
                let tool_event = Event {
                    id: next_id("tool-event"),
                    invocation_id: ctx.invocation_id.clone(),
                    author: tool.name().to_string(),
                    timestamp: SystemTime::now(),
                    content: Some(Content {
                        role: Role::Tool,
                        parts: vec![Part::ToolResponse(ToolResponse {
                            call_id: tool_call.id,
                            name: tool.name().to_string(),
                            result,
                        })],
                    }),
                    actions,
                    partial: false,
                };

                session_snapshot.state.extend(state_delta);
                session_snapshot.events.push(tool_event.clone());
                events.push(tool_event);
            }
        }

        Err(Error::msg("max tool steps exceeded"))
    }
}

fn tool_calls_from_event(event: &Event) -> Vec<ToolCall> {
    event
        .content
        .as_ref()
        .map(|content| {
            content
                .parts
                .iter()
                .filter_map(|part| match part {
                    Part::ToolCall(tool_call) => Some(tool_call.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn render_state_template(template: &str, session_snapshot: &Session) -> Result<String> {
    let mut output = String::new();
    let mut remaining = template;

    while let Some(start) = remaining.find('{') {
        output.push_str(&remaining[..start]);
        let after_start = &remaining[start + 1..];
        let Some(end) = after_start.find('}') else {
            output.push_str(&remaining[start..]);
            return Ok(output);
        };

        let placeholder = &after_start[..end];
        output.push_str(&render_placeholder(placeholder, session_snapshot)?);
        remaining = &after_start[end + 1..];
    }

    output.push_str(remaining);
    Ok(output)
}

fn render_placeholder(placeholder: &str, session_snapshot: &Session) -> Result<String> {
    let optional = placeholder.ends_with('?');
    let key = if optional {
        &placeholder[..placeholder.len() - 1]
    } else {
        placeholder
    };

    let Some(value) = session_snapshot.state.get(key) else {
        if optional {
            return Ok(String::new());
        }

        return Err(Error::msg(format!("missing state value: {key}")));
    };

    Ok(value
        .as_str()
        .map(ToString::to_string)
        .unwrap_or_else(|| value.to_string()))
}

fn next_id(prefix: &str) -> String {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{id}")
}

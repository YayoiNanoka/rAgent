use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use futures_util::StreamExt;

use crate::{
    Error, Result,
    agent::{Agent, AsyncEventStream, InvocationContext},
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::{Event, EventActions},
    model::{LlmRequest, LlmResponse, Model},
    session::Session,
    tool::{TRANSFER_TO_AGENT_TOOL_NAME, Tool, ToolContext, ToolDeclaration, TransferToAgentTool},
};

use super::{IncludeContents, LlmAgentCallbacks, LlmAgentConfig};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct LlmAgent {
    name: String,
    description: String,
    system_prompt: String,
    model: Box<dyn Model>,
    tools: Vec<Box<dyn Tool>>,
    sub_agents: Vec<Box<dyn Agent>>,
    max_steps: usize,
    include_contents: IncludeContents,
    callbacks: LlmAgentCallbacks,
}

impl LlmAgent {
    pub fn new(config: LlmAgentConfig) -> Self {
        let mut tools = config.tools;
        let transfer_targets = config
            .sub_agents
            .iter()
            .map(|agent| agent.name().to_string())
            .collect::<Vec<_>>();

        if !transfer_targets.is_empty()
            && !tools
                .iter()
                .any(|tool| tool.name() == TRANSFER_TO_AGENT_TOOL_NAME)
        {
            tools.push(Box::new(TransferToAgentTool::new(transfer_targets)));
        }

        Self {
            name: config.name,
            description: config.description,
            system_prompt: config.system_prompt,
            model: config.model,
            tools,
            sub_agents: config.sub_agents,
            max_steps: config.max_steps,
            include_contents: config.include_contents,
            callbacks: config.callbacks,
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
                output_schema: tool.output_schema().cloned(),
            })
            .collect()
    }

    fn tool_for_name(&self, name: &str) -> Option<&dyn Tool> {
        self.tools
            .iter()
            .find(|tool| tool.name() == name)
            .map(|tool| tool.as_ref())
    }

    fn generate_stream_with_callbacks(
        &self,
        ctx: &InvocationContext,
        mut request: LlmRequest,
    ) -> Result<Vec<LlmResponse>> {
        if let Some(response) = ctx.plugin_manager.run_before_model(ctx, &mut request)? {
            return Ok(vec![response]);
        }

        for callback in &self.callbacks.before_model {
            if let Some(response) = callback(ctx, &mut request)? {
                return Ok(vec![response]);
            }
        }

        let mut responses = Vec::new();
        for response in self.model.generate_stream(request.clone()) {
            let mut response = match response {
                Ok(response) => response,
                Err(err) => {
                    if let Some(response) =
                        ctx.plugin_manager.run_on_model_error(ctx, &request, &err)?
                    {
                        response
                    } else {
                        let mut recovered = None;
                        for callback in &self.callbacks.on_model_error {
                            if let Some(response) = callback(ctx, &request, &err)? {
                                recovered = Some(response);
                                break;
                            }
                        }

                        recovered.ok_or(err)?
                    }
                }
            };

            for callback in &self.callbacks.after_model {
                if let Some(replacement) = callback(ctx, &request, &mut response)? {
                    response = replacement;
                }
            }

            if let Some(replacement) =
                ctx.plugin_manager
                    .run_after_model(ctx, &request, &mut response)?
            {
                response = replacement;
            }

            responses.push(response);
        }

        Ok(responses)
    }

    fn run_tool_with_callbacks(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
        tool: &dyn Tool,
        tool_call: &ToolCall,
    ) -> Result<(serde_json::Value, EventActions)> {
        let mut tool_ctx = ToolContext {
            invocation_id: ctx.invocation_id.clone(),
            session_snapshot: session_snapshot.clone(),
            actions: EventActions::default(),
            artifacts: ctx.artifacts.clone(),
            memory: ctx.memory.clone(),
        };

        if let Some(result) = ctx
            .plugin_manager
            .run_before_tool(&mut tool_ctx, tool_call)?
        {
            return Ok((result, tool_ctx.actions));
        }

        for callback in &self.callbacks.before_tool {
            if let Some(result) = callback(&mut tool_ctx, tool_call)? {
                return Ok((result, tool_ctx.actions));
            }
        }

        let mut result = match tool.run(&mut tool_ctx, tool_call.args.clone()) {
            Ok(result) => result,
            Err(err) => {
                if let Some(result) =
                    ctx.plugin_manager
                        .run_on_tool_error(&mut tool_ctx, tool_call, &err)?
                {
                    return Ok((result, tool_ctx.actions));
                }

                for callback in &self.callbacks.on_tool_error {
                    if let Some(result) = callback(&mut tool_ctx, tool_call, &err)? {
                        return Ok((result, tool_ctx.actions));
                    }
                }

                return Err(err);
            }
        };

        for callback in &self.callbacks.after_tool {
            if let Some(replacement) = callback(&mut tool_ctx, tool_call, &mut result)? {
                result = replacement;
            }
        }

        if let Some(replacement) =
            ctx.plugin_manager
                .run_after_tool(&mut tool_ctx, tool_call, &mut result)?
        {
            result = replacement;
        }

        Ok((result, tool_ctx.actions))
    }

    fn event_from_content(&self, ctx: &InvocationContext, content: Content) -> Event {
        Event {
            id: next_id("llm-event"),
            invocation_id: ctx.invocation_id.clone(),
            branch: None,
            author: self.name.clone(),
            timestamp: SystemTime::now(),
            content: Some(content),
            actions: EventActions::default(),
            partial: false,
        }
    }

    fn finish_with_after_agent(
        &self,
        ctx: &InvocationContext,
        mut events: Vec<Event>,
    ) -> Result<Vec<Event>> {
        for callback in &self.callbacks.after_agent {
            if let Some(content) = callback(ctx, &events)? {
                events.push(self.event_from_content(ctx, content));
                break;
            }
        }

        if let Some(content) = ctx.plugin_manager.run_after_agent(ctx, &events)? {
            events.push(self.event_from_content(ctx, content));
        }

        Ok(events)
    }
}

impl Agent for LlmAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn sub_agents(&self) -> &[Box<dyn Agent>] {
        &self.sub_agents
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>> {
        if let Some(content) = ctx.plugin_manager.run_before_agent(&ctx)? {
            return Ok(vec![self.event_from_content(&ctx, content)]);
        }

        for callback in &self.callbacks.before_agent {
            if let Some(content) = callback(&ctx)? {
                return Ok(vec![self.event_from_content(&ctx, content)]);
            }
        }

        let max_steps = self.max_steps.max(1);
        let mut session_snapshot = ctx.session_snapshot.clone();
        let mut events = Vec::new();

        for _ in 0..max_steps {
            let request = self.build_request(&ctx, &session_snapshot)?;
            let responses = self.generate_stream_with_callbacks(&ctx, request)?;

            for response in responses {
                let model_event = Event {
                    id: next_id("llm-event"),
                    invocation_id: ctx.invocation_id.clone(),
                    branch: None,
                    author: self.name.clone(),
                    timestamp: SystemTime::now(),
                    content: response.content,
                    actions: EventActions::default(),
                    partial: response.partial,
                };

                events.push(model_event.clone());

                if model_event.partial {
                    continue;
                }

                let tool_calls = tool_calls_from_event(&model_event);
                session_snapshot.events.push(model_event);

                if tool_calls.is_empty() {
                    return self.finish_with_after_agent(&ctx, events);
                }

                for tool_call in tool_calls {
                    let tool = self
                        .tool_for_name(&tool_call.name)
                        .ok_or_else(|| Error::msg(format!("tool not found: {}", tool_call.name)))?;
                    let (result, actions) =
                        self.run_tool_with_callbacks(&ctx, &session_snapshot, tool, &tool_call)?;
                    let state_delta = actions.state_delta.clone();
                    let tool_event = Event {
                        id: next_id("tool-event"),
                        invocation_id: ctx.invocation_id.clone(),
                        branch: None,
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
                    let should_transfer = tool_event.actions.transfer_to_agent.is_some();
                    events.push(tool_event);

                    if should_transfer {
                        return Ok(events);
                    }
                }
            }
        }

        Err(Error::msg("max tool steps exceeded"))
    }

    fn run_async_stream(&self, ctx: InvocationContext) -> AsyncEventStream<'_> {
        Box::pin(async_stream::try_stream! {
            if let Some(content) = ctx.plugin_manager.run_before_agent(&ctx)? {
                yield self.event_from_content(&ctx, content);
                return;
            }

            for callback in &self.callbacks.before_agent {
                if let Some(content) = callback(&ctx)? {
                    yield self.event_from_content(&ctx, content);
                    return;
                }
            }

            let max_steps = self.max_steps.max(1);
            let mut session_snapshot = ctx.session_snapshot.clone();
            let mut events = Vec::new();

            for _ in 0..max_steps {
                let mut request = self.build_request(&ctx, &session_snapshot)?;
                let short_circuit_response =
                    if let Some(response) = ctx.plugin_manager.run_before_model(&ctx, &mut request)? {
                        Some(response)
                    } else {
                        let mut response = None;
                        for callback in &self.callbacks.before_model {
                            if let Some(callback_response) = callback(&ctx, &mut request)? {
                                response = Some(callback_response);
                                break;
                            }
                        }
                        response
                    };

                let mut responses = if let Some(response) = short_circuit_response {
                    Box::pin(futures_util::stream::iter(vec![Ok(response)]))
                } else {
                    self.model.generate_async_stream(request.clone())
                };

                while let Some(response) = responses.next().await {
                    let mut response = match response {
                        Ok(response) => response,
                        Err(err) => {
                            if let Some(response) =
                                ctx.plugin_manager.run_on_model_error(&ctx, &request, &err)?
                            {
                                response
                            } else {
                                let mut recovered = None;
                                for callback in &self.callbacks.on_model_error {
                                    if let Some(response) = callback(&ctx, &request, &err)? {
                                        recovered = Some(response);
                                        break;
                                    }
                                }

                                recovered.ok_or(err)?
                            }
                        }
                    };

                    for callback in &self.callbacks.after_model {
                        if let Some(replacement) = callback(&ctx, &request, &mut response)? {
                            response = replacement;
                        }
                    }

                    if let Some(replacement) =
                        ctx.plugin_manager
                            .run_after_model(&ctx, &request, &mut response)?
                    {
                        response = replacement;
                    }

                    let model_event = Event {
                        id: next_id("llm-event"),
                        invocation_id: ctx.invocation_id.clone(),
                        branch: None,
                        author: self.name.clone(),
                        timestamp: SystemTime::now(),
                        content: response.content,
                        actions: EventActions::default(),
                        partial: response.partial,
                    };

                    events.push(model_event.clone());
                    yield model_event.clone();

                    if model_event.partial {
                        continue;
                    }

                    let tool_calls = tool_calls_from_event(&model_event);
                    session_snapshot.events.push(model_event);

                    if tool_calls.is_empty() {
                        let existing_len = events.len();
                        let after_events = self.finish_with_after_agent(&ctx, events)?;
                        for event in after_events.into_iter().skip(existing_len) {
                            yield event;
                        }
                        return;
                    }

                    for tool_call in tool_calls {
                        let tool = self
                            .tool_for_name(&tool_call.name)
                            .ok_or_else(|| Error::msg(format!("tool not found: {}", tool_call.name)))?;
                        let (result, actions) =
                            self.run_tool_with_callbacks(&ctx, &session_snapshot, tool, &tool_call)?;
                        let state_delta = actions.state_delta.clone();
                        let tool_event = Event {
                            id: next_id("tool-event"),
                            invocation_id: ctx.invocation_id.clone(),
                            branch: None,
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
                        let should_transfer = tool_event.actions.transfer_to_agent.is_some();
                        events.push(tool_event.clone());
                        yield tool_event;

                        if should_transfer {
                            return;
                        }
                    }
                }
            }

            Err(Error::msg("max tool steps exceeded"))?;
        })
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

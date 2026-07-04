use std::{
    collections::HashMap,
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use futures_util::StreamExt;
use serde_json::Value;

use crate::{
    Error, Result,
    agent::{Agent, AsyncEventStream, InvocationContext},
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::{Event, EventActions},
    model::{LlmRequest, LlmResponse, Model},
    session::Session,
    telemetry::span_attr,
    tool::{
        IntoToolArc, REQUEST_CONFIRMATION_TOOL_NAME, TRANSFER_TO_AGENT_TOOL_NAME, Tool,
        ToolConfirmation, ToolContext, ToolDeclaration, Toolset, ToolsetContext,
        TransferToAgentTool, confirmation_request_args, original_tool_call_from_confirmation_args,
        schema::validate_output_schema, tool_confirmation_from_request_args,
    },
};

use super::{
    IncludeContents, InstructionProvider, LlmAgentCallbacks, LlmAgentConfig, TransferPolicy,
    contents_processor,
    structured_output::{
        SET_MODEL_RESPONSE_INSTRUCTION, SET_MODEL_RESPONSE_TOOL_NAME, SetModelResponseTool,
        structured_final_event,
    },
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct LlmAgent {
    name: String,
    description: String,
    global_instruction: Option<String>,
    system_prompt: String,
    instruction_provider: Option<InstructionProvider>,
    model: Box<dyn Model>,
    generate_content_config: Option<crate::model::GenerateContentConfig>,
    tools: Vec<Arc<dyn Tool>>,
    toolsets: Vec<Arc<dyn Toolset>>,
    sub_agents: Vec<Arc<dyn Agent>>,
    transfer_policy: TransferPolicy,
    max_steps: usize,
    include_contents: IncludeContents,
    callbacks: LlmAgentCallbacks,
    input_schema: Option<Value>,
    output_schema: Option<Value>,
    output_key: Option<String>,
}

struct ConfirmedToolCall {
    tool_call: ToolCall,
    confirmation: ToolConfirmation,
}

impl LlmAgent {
    pub fn new(config: LlmAgentConfig) -> Self {
        let tools = config
            .tools
            .into_iter()
            .map(IntoToolArc::into_tool_arc)
            .collect::<Vec<_>>();
        Self {
            name: config.name,
            description: config.description,
            global_instruction: config.global_instruction,
            system_prompt: config.system_prompt,
            instruction_provider: config.instruction_provider,
            model: config.model,
            generate_content_config: config.generate_content_config,
            tools,
            toolsets: config.toolsets,
            sub_agents: config.sub_agents,
            transfer_policy: config.transfer_policy,
            max_steps: config.max_steps,
            include_contents: config.include_contents,
            callbacks: config.callbacks,
            input_schema: config.input_schema,
            output_schema: config.output_schema,
            output_key: config.output_key,
        }
    }

    pub fn input_schema(&self) -> Option<&Value> {
        self.input_schema.as_ref()
    }

    pub fn output_schema(&self) -> Option<&Value> {
        self.output_schema.as_ref()
    }

    fn build_request(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
        visible_tools: &[Arc<dyn Tool>],
    ) -> Result<LlmRequest> {
        let use_set_model_response = visible_tools
            .iter()
            .any(|tool| tool.name() == SET_MODEL_RESPONSE_TOOL_NAME);
        let mut request = LlmRequest {
            model: self.model.name().to_string(),
            system_prompt: self.render_system_prompt(
                ctx,
                session_snapshot,
                use_set_model_response,
            )?,
            contents: contents_processor::build_contents(
                self.include_contents,
                &self.name,
                &session_snapshot.events,
            ),
            tools: self.tool_declarations(visible_tools),
            generate_content_config: self.generate_content_config.clone(),
            output_schema: if self.output_schema.is_some() && !use_set_model_response {
                self.output_schema.clone()
            } else {
                None
            },
        };

        let mut tool_ctx = ToolContext {
            invocation_id: ctx.invocation_id.clone(),
            tool_call_id: None,
            session_snapshot: session_snapshot.clone(),
            actions: EventActions::default(),
            confirmation: None,
            artifacts: ctx.artifacts.clone(),
            memory: ctx.memory.clone(),
        };
        for tool in visible_tools {
            tool.process_request(&mut tool_ctx, &mut request)?;
        }

        Ok(request)
    }

    fn render_system_prompt(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
        use_set_model_response: bool,
    ) -> Result<Option<String>> {
        let mut instructions = Vec::new();

        if let Some(global_instruction) = &self.global_instruction {
            if !global_instruction.is_empty() {
                instructions.push(render_state_template(global_instruction, session_snapshot)?);
            }
        }

        if !self.system_prompt.is_empty() {
            instructions.push(render_state_template(
                &self.system_prompt,
                session_snapshot,
            )?);
        }

        if let Some(provider) = &self.instruction_provider {
            if let Some(instruction) = provider(ctx, session_snapshot)? {
                if !instruction.is_empty() {
                    instructions.push(instruction);
                }
            }
        }

        if use_set_model_response {
            instructions.push(SET_MODEL_RESPONSE_INSTRUCTION.to_string());
        }

        if instructions.is_empty() {
            Ok(None)
        } else {
            Ok(Some(instructions.join("\n\n")))
        }
    }

    fn resolve_tools(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
    ) -> Result<Vec<Arc<dyn Tool>>> {
        let toolset_ctx = ToolsetContext::new(ctx, session_snapshot);
        let mut tools = self.tools.clone();
        for toolset in &self.toolsets {
            tools.extend(toolset.tools(&toolset_ctx)?);
        }

        if !tools
            .iter()
            .any(|tool| tool.name() == TRANSFER_TO_AGENT_TOOL_NAME)
        {
            let transfer_targets = self.transfer_targets(ctx);
            if !transfer_targets.is_empty() {
                tools.push(Arc::new(TransferToAgentTool::new(transfer_targets)));
            }
        }

        let mut names = std::collections::HashSet::new();
        for tool in &tools {
            let name = tool.name().to_string();
            if !names.insert(name.clone()) {
                return Err(Error::msg(format!("duplicate tool name: {name}")));
            }
        }

        Ok(tools)
    }

    fn transfer_targets(&self, ctx: &InvocationContext) -> Vec<String> {
        let mut targets = Vec::new();
        if self.transfer_policy.allow_sub_agents {
            targets.extend(self.sub_agents.iter().map(|agent| agent.name().to_string()));
        }
        if self.transfer_policy.allow_parent {
            if let Some(parent) = &ctx.parent_agent_name {
                targets.push(parent.clone());
            }
        }
        if self.transfer_policy.allow_peers {
            targets.extend(ctx.peer_agent_names.iter().cloned());
        }

        let mut seen = std::collections::HashSet::new();
        targets
            .into_iter()
            .filter(|target| seen.insert(target.clone()))
            .collect()
    }

    fn request_tools(&self, mut visible_tools: Vec<Arc<dyn Tool>>) -> Result<Vec<Arc<dyn Tool>>> {
        if let Some(output_schema) = &self.output_schema {
            if !visible_tools.is_empty() {
                if visible_tools
                    .iter()
                    .any(|tool| tool.name() == SET_MODEL_RESPONSE_TOOL_NAME)
                {
                    return Err(Error::msg(format!(
                        "tool name `{SET_MODEL_RESPONSE_TOOL_NAME}` is reserved for structured output"
                    )));
                }
                visible_tools.push(Arc::new(SetModelResponseTool::new(output_schema.clone())));
            }
        }

        Ok(visible_tools)
    }

    fn tool_declarations(&self, tools: &[Arc<dyn Tool>]) -> Vec<ToolDeclaration> {
        tools
            .iter()
            .filter(|tool| tool.is_model_visible())
            .map(|tool| ToolDeclaration {
                name: tool.name().to_string(),
                description: tool.description().to_string(),
                input_schema: tool.input_schema().cloned(),
                output_schema: tool.output_schema().cloned(),
            })
            .collect()
    }

    fn tool_for_name<'a>(&self, tools: &'a [Arc<dyn Tool>], name: &str) -> Option<&'a dyn Tool> {
        tools
            .iter()
            .find(|tool| tool.name() == name)
            .map(|tool| tool.as_ref())
    }

    fn apply_final_output_actions(&self, event: &mut Event) -> Result<()> {
        if event.partial {
            return Ok(());
        }

        let Some(content) = &event.content else {
            return Ok(());
        };

        if tool_calls_from_event(event).is_empty() {
            if let Some(output_schema) = &self.output_schema {
                let output = parse_json_text_content(content)?;
                validate_output_schema(Some(output_schema), &output)?;
                if let Some(output_key) = &self.output_key {
                    event.actions.state_delta.insert(output_key.clone(), output);
                }
                return Ok(());
            }

            if let Some(output_key) = &self.output_key {
                event.actions.state_delta.insert(
                    output_key.clone(),
                    Value::String(text_from_content(content)),
                );
            }
        }

        Ok(())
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

        let span_id = ctx.telemetry.start_span(
            "model.generate",
            vec![
                span_attr("model", self.model.name()),
                span_attr("agent", &self.name),
                span_attr("content_count", request.contents.len()),
                span_attr("tool_count", request.tools.len()),
            ],
        );
        let mut responses = Vec::new();
        for response in self.model.generate_stream(request.clone()) {
            let mut response = match response {
                Ok(response) => response,
                Err(err) => {
                    ctx.telemetry.record_error(span_id, &err);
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

                        let Some(response) = recovered else {
                            ctx.telemetry.end_span(span_id);
                            return Err(err);
                        };
                        response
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

            if !response.partial {
                if let Some(usage) = &response.usage {
                    ctx.telemetry.record_model_usage(span_id, usage);
                }
            }

            responses.push(response);
        }

        ctx.telemetry.end_span(span_id);
        Ok(responses)
    }

    fn run_tool_with_callbacks(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
        tool: &dyn Tool,
        tool_call: &ToolCall,
        confirmation: Option<ToolConfirmation>,
    ) -> Result<(serde_json::Value, EventActions)> {
        let span_id = ctx.telemetry.start_span(
            "tool.run",
            vec![
                span_attr("tool", tool.name()),
                span_attr("tool_call_id", &tool_call.id),
                span_attr("long_running", tool.is_long_running()),
            ],
        );
        let result = self.run_tool_with_callbacks_inner(
            ctx,
            session_snapshot,
            tool,
            tool_call,
            confirmation,
        );
        if let Err(err) = &result {
            ctx.telemetry.record_error(span_id, err);
        }
        ctx.telemetry.end_span(span_id);
        result
    }

    fn run_tool_with_callbacks_inner(
        &self,
        ctx: &InvocationContext,
        session_snapshot: &Session,
        tool: &dyn Tool,
        tool_call: &ToolCall,
        confirmation: Option<ToolConfirmation>,
    ) -> Result<(serde_json::Value, EventActions)> {
        let mut tool_ctx = ToolContext {
            invocation_id: ctx.invocation_id.clone(),
            tool_call_id: Some(tool_call.id.clone()),
            session_snapshot: session_snapshot.clone(),
            actions: EventActions::default(),
            confirmation,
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

    fn confirmation_request_event(
        &self,
        ctx: &InvocationContext,
        tool_call: &ToolCall,
        confirmation: ToolConfirmation,
    ) -> Event {
        let mut actions = EventActions::default();
        actions
            .requested_tool_confirmations
            .insert(tool_call.id.clone(), confirmation.clone());
        actions.skip_summarization = true;

        Event {
            id: next_id("confirmation-event"),
            invocation_id: ctx.invocation_id.clone(),
            branch: None,
            author: self.name.clone(),
            timestamp: SystemTime::now(),
            content: Some(Content {
                role: Role::Model,
                parts: vec![Part::ToolCall(ToolCall {
                    id: format!("confirmation-{}", tool_call.id),
                    name: REQUEST_CONFIRMATION_TOOL_NAME.to_string(),
                    args: confirmation_request_args(&confirmation, tool_call),
                })],
            }),
            actions,
            partial: false,
        }
    }

    fn tool_response_event(
        &self,
        ctx: &InvocationContext,
        tool_name: String,
        call_id: String,
        result: serde_json::Value,
        actions: EventActions,
    ) -> Event {
        Event {
            id: next_id("tool-event"),
            invocation_id: ctx.invocation_id.clone(),
            branch: None,
            author: tool_name.clone(),
            timestamp: SystemTime::now(),
            content: Some(Content {
                role: Role::Tool,
                parts: vec![Part::ToolResponse(ToolResponse {
                    call_id,
                    name: tool_name,
                    result,
                })],
            }),
            actions,
            partial: false,
        }
    }

    fn finalize_tool_actions(
        &self,
        mut actions: EventActions,
        tool: &dyn Tool,
        tool_call: &ToolCall,
    ) -> EventActions {
        if tool.is_long_running() {
            actions.long_running_tool_ids.push(tool_call.id.clone());
            actions.skip_summarization = true;
        }

        actions
    }

    fn rejected_tool_response_event(&self, ctx: &InvocationContext, tool_call: &ToolCall) -> Event {
        self.tool_response_event(
            ctx,
            tool_call.name.clone(),
            tool_call.id.clone(),
            serde_json::json!({
                "status": "rejected",
                "error": {
                    "code": "confirmation_rejected",
                    "message": "tool call rejected by user"
                }
            }),
            EventActions::default(),
        )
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

    fn sub_agents(&self) -> &[Arc<dyn Agent>] {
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
        let mut resumed_confirmation = confirmed_tool_call_from_session(&session_snapshot);
        let mut events = Vec::new();

        for _ in 0..max_steps {
            if let Some(confirmed_tool_call) = resumed_confirmation.take() {
                let tool_call = confirmed_tool_call.tool_call;
                let tool_event = if confirmed_tool_call.confirmation.confirmed == Some(false) {
                    self.rejected_tool_response_event(&ctx, &tool_call)
                } else {
                    let visible_tools =
                        self.request_tools(self.resolve_tools(&ctx, &session_snapshot)?)?;
                    let tool = self
                        .tool_for_name(&visible_tools, &tool_call.name)
                        .ok_or_else(|| {
                            Error::msg(format!(
                                "tool not visible in current invocation: {}",
                                tool_call.name
                            ))
                        })?;
                    let (result, actions) = self.run_tool_with_callbacks(
                        &ctx,
                        &session_snapshot,
                        tool,
                        &tool_call,
                        Some(confirmed_tool_call.confirmation),
                    )?;
                    let actions = self.finalize_tool_actions(actions, tool, &tool_call);
                    self.tool_response_event(
                        &ctx,
                        tool.name().to_string(),
                        tool_call.id.clone(),
                        result,
                        actions,
                    )
                };

                let state_delta = tool_event.actions.state_delta.clone();
                session_snapshot.state.extend(state_delta);
                session_snapshot.events.push(tool_event.clone());
                let should_end_run = should_end_after_tool_event(&tool_event);
                events.push(tool_event);

                if should_end_run {
                    return Ok(events);
                }

                continue;
            }

            let visible_tools = self.request_tools(self.resolve_tools(&ctx, &session_snapshot)?)?;
            let request = self.build_request(&ctx, &session_snapshot, &visible_tools)?;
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
                    let last_index = events
                        .len()
                        .checked_sub(1)
                        .ok_or_else(|| Error::msg("missing model event"))?;
                    self.apply_final_output_actions(&mut events[last_index])?;
                    return self.finish_with_after_agent(&ctx, events);
                }

                for tool_call in tool_calls {
                    let tool = self
                        .tool_for_name(&visible_tools, &tool_call.name)
                        .ok_or_else(|| {
                            Error::msg(format!(
                                "tool not visible in current invocation: {}",
                                tool_call.name
                            ))
                        })?;
                    if let Some(confirmation) = tool.confirmation(&tool_call.args) {
                        let confirmation_event =
                            self.confirmation_request_event(&ctx, &tool_call, confirmation);
                        session_snapshot.events.push(confirmation_event.clone());
                        events.push(confirmation_event);
                        return Ok(events);
                    }

                    let (result, actions) = self.run_tool_with_callbacks(
                        &ctx,
                        &session_snapshot,
                        tool,
                        &tool_call,
                        None,
                    )?;
                    let actions = self.finalize_tool_actions(actions, tool, &tool_call);
                    let state_delta = actions.state_delta.clone();
                    let structured_output =
                        (tool.name() == SET_MODEL_RESPONSE_TOOL_NAME).then(|| result.clone());
                    let tool_event = self.tool_response_event(
                        &ctx,
                        tool.name().to_string(),
                        tool_call.id.clone(),
                        result,
                        actions,
                    );

                    session_snapshot.state.extend(state_delta);
                    session_snapshot.events.push(tool_event.clone());
                    let should_end_run = should_end_after_tool_event(&tool_event);
                    events.push(tool_event);

                    if should_end_run {
                        return Ok(events);
                    }

                    if let Some(output) = structured_output {
                        let final_event = structured_final_event(
                            &ctx.invocation_id,
                            None,
                            &self.name,
                            output,
                            self.output_key.as_deref(),
                        )?;
                        events.push(final_event);
                        return self.finish_with_after_agent(&ctx, events);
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
            let mut resumed_confirmation = confirmed_tool_call_from_session(&session_snapshot);
            let mut events = Vec::new();

            for _ in 0..max_steps {
                if let Some(confirmed_tool_call) = resumed_confirmation.take() {
                    let tool_call = confirmed_tool_call.tool_call;
                    let tool_event = if confirmed_tool_call.confirmation.confirmed == Some(false) {
                        self.rejected_tool_response_event(&ctx, &tool_call)
                    } else {
                        let visible_tools =
                            self.request_tools(self.resolve_tools(&ctx, &session_snapshot)?)?;
                        let tool = self
                            .tool_for_name(&visible_tools, &tool_call.name)
                            .ok_or_else(|| {
                                Error::msg(format!(
                                    "tool not visible in current invocation: {}",
                                    tool_call.name
                                ))
                            })?;
                        let (result, actions) = self.run_tool_with_callbacks(
                            &ctx,
                            &session_snapshot,
                            tool,
                            &tool_call,
                            Some(confirmed_tool_call.confirmation),
                        )?;
                        let actions = self.finalize_tool_actions(actions, tool, &tool_call);
                        self.tool_response_event(
                            &ctx,
                            tool.name().to_string(),
                            tool_call.id.clone(),
                            result,
                            actions,
                        )
                    };

                    let state_delta = tool_event.actions.state_delta.clone();
                    session_snapshot.state.extend(state_delta);
                    session_snapshot.events.push(tool_event.clone());
                    let should_end_run = should_end_after_tool_event(&tool_event);
                    events.push(tool_event.clone());
                    yield tool_event;

                    if should_end_run {
                        return;
                    }

                    continue;
                }

                let visible_tools =
                    self.request_tools(self.resolve_tools(&ctx, &session_snapshot)?)?;
                let mut request = self.build_request(&ctx, &session_snapshot, &visible_tools)?;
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

                    let mut model_event = Event {
                        id: next_id("llm-event"),
                        invocation_id: ctx.invocation_id.clone(),
                        branch: None,
                        author: self.name.clone(),
                        timestamp: SystemTime::now(),
                        content: response.content,
                        actions: EventActions::default(),
                        partial: response.partial,
                    };

                    if !model_event.partial && tool_calls_from_event(&model_event).is_empty() {
                        self.apply_final_output_actions(&mut model_event)?;
                    }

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
                            .tool_for_name(&visible_tools, &tool_call.name)
                            .ok_or_else(|| {
                                Error::msg(format!(
                                    "tool not visible in current invocation: {}",
                                    tool_call.name
                                ))
                            })?;
                        if let Some(confirmation) = tool.confirmation(&tool_call.args) {
                            let confirmation_event =
                                self.confirmation_request_event(&ctx, &tool_call, confirmation);
                            session_snapshot.events.push(confirmation_event.clone());
                            events.push(confirmation_event.clone());
                            yield confirmation_event;
                            return;
                        }

                        let (result, actions) = self.run_tool_with_callbacks(
                            &ctx,
                            &session_snapshot,
                            tool,
                            &tool_call,
                            None,
                        )?;
                        let actions = self.finalize_tool_actions(actions, tool, &tool_call);
                        let state_delta = actions.state_delta.clone();
                        let structured_output = (tool.name() == SET_MODEL_RESPONSE_TOOL_NAME)
                            .then(|| result.clone());
                        let tool_event = self.tool_response_event(
                            &ctx,
                            tool.name().to_string(),
                            tool_call.id.clone(),
                            result,
                            actions,
                        );

                        session_snapshot.state.extend(state_delta);
                        session_snapshot.events.push(tool_event.clone());
                        let should_end_run = should_end_after_tool_event(&tool_event);
                        events.push(tool_event.clone());
                        yield tool_event;

                        if should_end_run {
                            return;
                        }

                        if let Some(output) = structured_output {
                            let final_event = structured_final_event(
                                &ctx.invocation_id,
                                None,
                                &self.name,
                                output,
                                self.output_key.as_deref(),
                            )?;
                            events.push(final_event.clone());
                            yield final_event;

                            let existing_len = events.len();
                            let after_events = self.finish_with_after_agent(&ctx, events)?;
                            for event in after_events.into_iter().skip(existing_len) {
                                yield event;
                            }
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

fn should_end_after_tool_event(event: &Event) -> bool {
    event.actions.skip_summarization
        || event.actions.transfer_to_agent.is_some()
        || !event.actions.long_running_tool_ids.is_empty()
}

fn parse_json_text_content(content: &Content) -> Result<Value> {
    let text = text_from_content(content);
    serde_json::from_str(&text)
        .map_err(|err| Error::msg(format!("model output is not valid JSON: {err}")))
}

fn text_from_content(content: &Content) -> String {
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

fn confirmed_tool_call_from_session(session: &Session) -> Option<ConfirmedToolCall> {
    let mut requests = HashMap::new();
    let mut responses = Vec::new();

    for (index, event) in session.events.iter().enumerate() {
        let Some(content) = &event.content else {
            continue;
        };

        for part in &content.parts {
            match part {
                Part::ToolCall(call) if call.name == REQUEST_CONFIRMATION_TOOL_NAME => {
                    let Some(original_tool_call) =
                        original_tool_call_from_confirmation_args(&call.args)
                    else {
                        continue;
                    };
                    let Some(confirmation) = tool_confirmation_from_request_args(&call.args) else {
                        continue;
                    };
                    requests.insert(call.id.clone(), (index, original_tool_call, confirmation));
                }
                Part::ToolResponse(response) if response.name == REQUEST_CONFIRMATION_TOOL_NAME => {
                    if let Some(confirmed) = response
                        .result
                        .get("confirmed")
                        .and_then(serde_json::Value::as_bool)
                    {
                        responses.push((index, response.call_id.clone(), confirmed));
                    }
                }
                _ => {}
            }
        }
    }

    for (response_index, confirmation_call_id, confirmed) in responses.into_iter().rev() {
        let Some((_, original_tool_call, confirmation)) = requests.get(&confirmation_call_id)
        else {
            continue;
        };

        if has_tool_response_after(session, &original_tool_call.id, response_index) {
            continue;
        }

        return Some(ConfirmedToolCall {
            tool_call: original_tool_call.clone(),
            confirmation: confirmation.clone().resolved(confirmed),
        });
    }

    None
}

fn has_tool_response_after(session: &Session, call_id: &str, after_index: usize) -> bool {
    session
        .events
        .iter()
        .enumerate()
        .skip(after_index + 1)
        .any(|(_, event)| {
            event
                .content
                .as_ref()
                .map(|content| {
                    content.parts.iter().any(|part| match part {
                        Part::ToolResponse(response) => {
                            response.name != REQUEST_CONFIRMATION_TOOL_NAME
                                && response.call_id == call_id
                        }
                        _ => false,
                    })
                })
                .unwrap_or(false)
        })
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

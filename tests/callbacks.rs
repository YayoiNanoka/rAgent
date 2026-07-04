use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::{Value, json};

use r_agent::{
    Error, Result,
    agent::{Agent, InvocationContext},
    artifact::ArtifactFacade,
    content::{Content, Part, Role, ToolCall, ToolResponse},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    memory::MemoryFacade,
    model::{FakeModel, LlmRequest, LlmResponse, Model},
    plugin::PluginManager,
    session::Session,
    telemetry::NoopTelemetry,
    tool::{Tool, ToolContext},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn tool_call_content() -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: "get_weather".to_string(),
            args: json!({ "city": "Tokyo" }),
        })],
    }
}

fn context() -> InvocationContext {
    InvocationContext {
        app_name: "demo_app".to_string(),
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        session_snapshot: Session::new("demo_app", "user-1", "session-1"),
        agent_name: "assistant".to_string(),
        parent_agent_name: None,
        peer_agent_names: Vec::new(),
        user_input: text_content(Role::User, "weather in Tokyo?"),
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
        plugin_manager: PluginManager::default(),
        telemetry: Arc::new(NoopTelemetry::new()),
    }
}

struct CountingWeatherTool {
    calls: Arc<AtomicUsize>,
}

impl Tool for CountingWeatherTool {
    fn name(&self) -> &str {
        "get_weather"
    }

    fn description(&self) -> &str {
        "Gets the weather for a city."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, _ctx: &mut ToolContext, args: Value) -> Result<Value> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        Ok(json!({ "forecast": "real", "city": args["city"] }))
    }
}

struct FailingModel;

impl Model for FailingModel {
    fn name(&self) -> &str {
        "failing-model"
    }

    fn generate(&self, _request: LlmRequest) -> Result<LlmResponse> {
        Err(Error::msg("model failed"))
    }
}

struct FailingTool;

impl Tool for FailingTool {
    fn name(&self) -> &str {
        "get_weather"
    }

    fn description(&self) -> &str {
        "Fails to get the weather."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, _ctx: &mut ToolContext, _args: Value) -> Result<Value> {
        Err(Error::msg("tool failed"))
    }
}

#[test]
fn before_agent_callback_can_return_content_and_skip_agent_flow() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "should not be used")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.before_agent.push(Box::new(|_| {
        Ok(Some(text_content(Role::Model, "before agent response")))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].content,
        Some(text_content(Role::Model, "before agent response"))
    );
    assert!(model_handle.requests().is_empty());
}

#[test]
fn after_agent_callback_can_append_agent_event() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "model response")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.after_agent.push(Box::new(|_, _| {
        Ok(Some(text_content(Role::Model, "after agent response")))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(events.len(), 2);
    assert_eq!(
        events[0].content,
        Some(text_content(Role::Model, "model response"))
    );
    assert_eq!(
        events[1].content,
        Some(text_content(Role::Model, "after agent response"))
    );
}

#[test]
fn before_model_callback_can_return_cached_response_and_skip_model() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "should not be used")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.before_model.push(Box::new(|_, _| {
        Ok(Some(LlmResponse {
            content: Some(text_content(Role::Model, "cached response")),
            partial: false,
            usage: None,
            metadata: None,
        }))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].content,
        Some(text_content(Role::Model, "cached response"))
    );
    assert!(model_handle.requests().is_empty());
}

#[test]
fn after_model_callback_can_replace_model_response() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "model response")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.after_model.push(Box::new(|_, _, _| {
        Ok(Some(LlmResponse {
            content: Some(text_content(Role::Model, "after model response")),
            partial: false,
            usage: None,
            metadata: None,
        }))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].content,
        Some(text_content(Role::Model, "after model response"))
    );
}

#[test]
fn on_model_error_callback_can_recover_with_response() {
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.on_model_error.push(Box::new(|_, _, _| {
        Ok(Some(LlmResponse {
            content: Some(text_content(Role::Model, "recovered model response")),
            partial: false,
            usage: None,
            metadata: None,
        }))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(FailingModel),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].content,
        Some(text_content(Role::Model, "recovered model response"))
    );
}

#[test]
fn before_tool_callback_can_return_result_and_skip_tool() {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(text_content(Role::Model, "It is cached weather.")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let model_handle = model.clone();
    let tool_calls = Arc::new(AtomicUsize::new(0));
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.before_tool.push(Box::new(|_, _| {
        Ok(Some(json!({ "forecast": "cached", "city": "Tokyo" })))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(CountingWeatherTool {
            calls: tool_calls.clone(),
        })],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(tool_calls.load(Ordering::Relaxed), 0);
    assert_eq!(
        events[1].content,
        Some(Content {
            role: Role::Tool,
            parts: vec![Part::ToolResponse(ToolResponse {
                call_id: "call-1".to_string(),
                name: "get_weather".to_string(),
                result: json!({ "forecast": "cached", "city": "Tokyo" }),
            })],
        })
    );
    assert_eq!(
        model_handle.requests()[1].contents[1],
        events[1].content.clone().unwrap()
    );
}

#[test]
fn after_tool_callback_can_replace_tool_result() {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(text_content(Role::Model, "It is patched weather.")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let model_handle = model.clone();
    let tool_calls = Arc::new(AtomicUsize::new(0));
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.after_tool.push(Box::new(|_, _, _| {
        Ok(Some(json!({ "forecast": "patched", "city": "Tokyo" })))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(CountingWeatherTool {
            calls: tool_calls.clone(),
        })],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(tool_calls.load(Ordering::Relaxed), 1);
    assert_eq!(
        events[1].content,
        Some(Content {
            role: Role::Tool,
            parts: vec![Part::ToolResponse(ToolResponse {
                call_id: "call-1".to_string(),
                name: "get_weather".to_string(),
                result: json!({ "forecast": "patched", "city": "Tokyo" }),
            })],
        })
    );
    assert_eq!(
        model_handle.requests()[1].contents[1],
        events[1].content.clone().unwrap()
    );
}

#[test]
fn on_tool_error_callback_can_recover_with_result() {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(text_content(Role::Model, "It is recovered weather.")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let mut callbacks = LlmAgentCallbacks::default();
    callbacks.on_tool_error.push(Box::new(|_, _, _| {
        Ok(Some(json!({ "forecast": "recovered", "city": "Tokyo" })))
    }));
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(FailingTool)],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks,
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let events = agent.run(context()).unwrap();

    assert_eq!(
        events[1].content,
        Some(Content {
            role: Role::Tool,
            parts: vec![Part::ToolResponse(ToolResponse {
                call_id: "call-1".to_string(),
                name: "get_weather".to_string(),
                result: json!({ "forecast": "recovered", "city": "Tokyo" }),
            })],
        })
    );
}

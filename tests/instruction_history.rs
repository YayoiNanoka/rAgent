use std::{sync::Arc, time::UNIX_EPOCH};

use serde_json::json;

use r_agent::{
    agent::{Agent, InvocationContext},
    artifact::ArtifactFacade,
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    memory::MemoryFacade,
    model::{FakeModel, LlmResponse},
    plugin::PluginManager,
    session::Session,
    telemetry::NoopTelemetry,
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn event(id: &str, invocation_id: &str, author: &str, content: Content, partial: bool) -> Event {
    Event {
        id: id.to_string(),
        invocation_id: invocation_id.to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(content),
        actions: EventActions::default(),
        partial,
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

fn tool_response_content() -> Content {
    Content {
        role: Role::Tool,
        parts: vec![Part::ToolResponse(ToolResponse {
            call_id: "call-1".to_string(),
            name: "get_weather".to_string(),
            result: json!({ "forecast": "sunny" }),
        })],
    }
}

fn context_with_session(session_snapshot: Session, invocation_id: &str) -> InvocationContext {
    InvocationContext {
        app_name: "demo_app".to_string(),
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        invocation_id: invocation_id.to_string(),
        session_snapshot,
        agent_name: "assistant".to_string(),
        parent_agent_name: None,
        peer_agent_names: Vec::new(),
        user_input: text_content(Role::User, "current question"),
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
        plugin_manager: PluginManager::default(),
        telemetry: Arc::new(NoopTelemetry::new()),
    }
}

fn agent_with_prompt(
    system_prompt: &str,
    include_contents: IncludeContents,
    model: FakeModel,
) -> LlmAgent {
    LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: system_prompt.to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    })
}

#[test]
fn system_prompt_injects_required_and_optional_state_values() {
    let response = LlmResponse {
        content: Some(text_content(Role::Model, "hello")),
        partial: false,
        usage: None,
        metadata: None,
    };
    let model = FakeModel::new("fake-model", response);
    let model_handle = model.clone();
    let agent = agent_with_prompt(
        "Reply to {user_name} in {language?}.",
        IncludeContents::Default,
        model,
    );
    let mut session = Session::new("demo_app", "user-1", "session-1");
    session
        .state
        .insert("user_name".to_string(), json!("Yayoi"));

    agent
        .run(context_with_session(session, "invocation-1"))
        .unwrap();

    let requests = model_handle.requests();
    assert_eq!(
        requests[0].system_prompt,
        Some("Reply to Yayoi in .".to_string())
    );
}

#[test]
fn system_prompt_errors_when_required_state_value_is_missing() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "hello")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let agent = agent_with_prompt("Reply to {missing_name}.", IncludeContents::Default, model);
    let session = Session::new("demo_app", "user-1", "session-1");

    let err = agent
        .run(context_with_session(session, "invocation-1"))
        .unwrap_err();

    assert_eq!(err.to_string(), "missing state value: missing_name");
}

#[test]
fn include_contents_default_keeps_non_partial_history_in_order() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "final")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let agent = agent_with_prompt("", IncludeContents::Default, model);
    let mut session = Session::new("demo_app", "user-1", "session-1");
    let old_user = event(
        "event-1",
        "invocation-0",
        "user",
        text_content(Role::User, "old question"),
        false,
    );
    let partial = event(
        "event-2",
        "invocation-0",
        "assistant",
        text_content(Role::Model, "partial answer"),
        true,
    );
    let tool_call = event(
        "event-3",
        "invocation-1",
        "assistant",
        tool_call_content(),
        false,
    );
    let tool_response = event(
        "event-4",
        "invocation-1",
        "get_weather",
        tool_response_content(),
        false,
    );
    let current_user = event(
        "event-5",
        "invocation-1",
        "user",
        text_content(Role::User, "current question"),
        false,
    );
    session.events = vec![
        old_user.clone(),
        partial,
        tool_call.clone(),
        tool_response.clone(),
        current_user.clone(),
    ];

    agent
        .run(context_with_session(session, "invocation-1"))
        .unwrap();

    let requests = model_handle.requests();
    assert_eq!(
        requests[0].contents,
        vec![
            old_user.content.unwrap(),
            tool_call.content.unwrap(),
            tool_response.content.unwrap(),
            current_user.content.unwrap(),
        ]
    );
}

#[test]
fn include_contents_none_keeps_current_turn_instead_of_current_invocation() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "final")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let agent = agent_with_prompt("", IncludeContents::None, model);
    let mut session = Session::new("demo_app", "user-1", "session-1");
    let old_user = event(
        "event-1",
        "invocation-0",
        "user",
        text_content(Role::User, "old question"),
        false,
    );
    let current_user = event(
        "event-2",
        "invocation-previous",
        "user",
        text_content(Role::User, "current question"),
        false,
    );
    let tool_call = event(
        "event-3",
        "invocation-previous",
        "assistant",
        tool_call_content(),
        false,
    );
    let tool_response = event(
        "event-4",
        "invocation-previous",
        "get_weather",
        tool_response_content(),
        false,
    );
    session.events = vec![
        old_user,
        current_user.clone(),
        tool_call.clone(),
        tool_response.clone(),
    ];

    agent
        .run(context_with_session(session, "invocation-1"))
        .unwrap();

    let requests = model_handle.requests();
    assert_eq!(
        requests[0].contents,
        vec![
            current_user.content.unwrap(),
            tool_call.content.unwrap(),
            tool_response.content.unwrap(),
        ]
    );
}

#[test]
fn include_contents_converts_foreign_agent_events_to_user_context() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "final")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let agent = agent_with_prompt("", IncludeContents::None, model);
    let mut session = Session::new("demo_app", "user-1", "session-1");
    let old_user = event(
        "event-1",
        "invocation-0",
        "user",
        text_content(Role::User, "old question"),
        false,
    );
    let foreign_agent = event(
        "event-2",
        "invocation-1",
        "planner",
        text_content(Role::Model, "transfer to assistant"),
        false,
    );
    let assistant_tool_call = event(
        "event-3",
        "invocation-1",
        "assistant",
        tool_call_content(),
        false,
    );
    session.events = vec![old_user, foreign_agent, assistant_tool_call.clone()];

    agent
        .run(context_with_session(session, "invocation-1"))
        .unwrap();

    let requests = model_handle.requests();
    assert_eq!(
        requests[0].contents,
        vec![
            text_content(
                Role::User,
                "For context:\n[planner] said: transfer to assistant"
            ),
            assistant_tool_call.content.unwrap(),
        ]
    );
}

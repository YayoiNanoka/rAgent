use std::{sync::Arc, time::UNIX_EPOCH};

use r_agent::{
    agent::{Agent, InvocationContext},
    artifact::ArtifactFacade,
    content::{Content, Part, Role},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    memory::MemoryFacade,
    model::{FakeModel, LlmRequest, LlmResponse, Model},
    plugin::PluginManager,
    runner::Runner,
    session::{InMemorySessionService, Session, SessionService},
    telemetry::NoopTelemetry,
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn text_event(id: &str, invocation_id: &str, author: &str, role: Role, text: &str) -> Event {
    Event {
        id: id.to_string(),
        invocation_id: invocation_id.to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(text_content(role, text)),
        actions: EventActions::default(),
        partial: false,
    }
}

fn context_with_session(session_snapshot: Session) -> InvocationContext {
    InvocationContext {
        app_name: "demo_app".to_string(),
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        session_snapshot,
        agent_name: "assistant".to_string(),
        parent_agent_name: None,
        peer_agent_names: Vec::new(),
        user_input: text_content(Role::User, "latest question"),
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
        plugin_manager: PluginManager::default(),
        telemetry: Arc::new(NoopTelemetry::new()),
    }
}

#[test]
fn fake_model_returns_configured_response_and_records_request() {
    let response = LlmResponse {
        content: Some(text_content(Role::Model, "fixed response")),
        partial: false,
        usage: None,
        metadata: None,
    };
    let model = FakeModel::new("fake-model", response.clone());
    let request = LlmRequest {
        model: "fake-model".to_string(),
        system_prompt: Some("You are helpful.".to_string()),
        contents: vec![text_content(Role::User, "hello")],
        tools: Vec::new(),
        generate_content_config: None,
        output_schema: None,
    };

    let actual = model.generate(request.clone()).unwrap();

    assert_eq!(actual, response);
    assert_eq!(model.requests(), vec![request]);
}

#[test]
fn llm_agent_builds_request_from_session_snapshot_and_returns_final_event() {
    let response = LlmResponse {
        content: Some(text_content(Role::Model, "answer from model")),
        partial: false,
        usage: None,
        metadata: None,
    };
    let model = FakeModel::new("fake-model", response.clone());
    let model_handle = model.clone();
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
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    let mut session = Session::new("demo_app", "user-1", "session-1");
    let user_event = text_event("event-1", "invocation-0", "user", Role::User, "hello");
    let model_event = text_event(
        "event-2",
        "invocation-0",
        "assistant",
        Role::Model,
        "hello back",
    );
    session.events.push(user_event.clone());
    session.events.push(model_event.clone());

    let events = agent.run(context_with_session(session)).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].author, "assistant");
    assert_eq!(events[0].invocation_id, "invocation-1");
    assert_eq!(events[0].content, response.content);
    assert!(!events[0].partial);
    assert!(events[0].is_final_response());

    let requests = model_handle.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].model, "fake-model");
    assert_eq!(
        requests[0].system_prompt,
        Some("You are helpful.".to_string())
    );
    assert_eq!(
        requests[0].contents,
        vec![user_event.content.unwrap(), model_event.content.unwrap(),]
    );
    assert!(requests[0].tools.is_empty());
}

#[test]
fn runner_persists_llm_agent_response() {
    let response = LlmResponse {
        content: Some(text_content(Role::Model, "answer from model")),
        partial: false,
        usage: None,
        metadata: None,
    };
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(FakeModel::new("fake-model", response.clone())),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let run_events = runner
        .run("user-1", "session-1", text_content(Role::User, "hello"))
        .unwrap();

    assert_eq!(run_events.len(), 2);
    assert_eq!(run_events[0].author, "user");
    assert_eq!(run_events[1].author, "assistant");
    assert_eq!(run_events[1].content, response.content);

    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(stored_session.events, run_events);
}

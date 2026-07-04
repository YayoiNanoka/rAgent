use std::{sync::Arc, time::UNIX_EPOCH};

use serde_json::json;

use r_agent::{
    Result,
    content::{Content, Part, Role, ToolCall},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    memory::{InMemoryMemoryService, LoadMemoryTool, MemoryService, SearchMemoryRequest},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, Session},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn text_event(id: &str, author: &str, text: &str) -> Event {
    Event {
        id: id.to_string(),
        invocation_id: "invocation-1".to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(text_content(Role::Model, text)),
        actions: EventActions::default(),
        partial: false,
    }
}

fn tool_call_content() -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: "load_memory".to_string(),
            args: json!({ "query": "rust language" }),
        })],
    }
}

#[test]
fn session_can_be_added_to_memory_and_searched() {
    let service = InMemoryMemoryService::new();
    let mut session = Session::new("demo_app", "user-1", "session-1");
    session
        .events
        .push(text_event("event-1", "user", "I like the Rust language."));
    session.events.push(text_event(
        "event-2",
        "assistant",
        "Rust is a systems language.",
    ));

    service.add_session_to_memory(session).unwrap();

    let response = service
        .search_memory(SearchMemoryRequest {
            app_name: "demo_app".to_string(),
            user_id: "user-1".to_string(),
            query: "rust".to_string(),
        })
        .unwrap();

    assert_eq!(response.memories.len(), 2);
    assert_eq!(response.memories[0].id, "event-1");
    assert_eq!(response.memories[1].id, "event-2");
}

#[test]
fn memory_search_is_scoped_to_app_and_user() {
    let service = InMemoryMemoryService::new();
    let mut session = Session::new("demo_app", "user-1", "session-1");
    session
        .events
        .push(text_event("event-1", "user", "I like Rust."));
    service.add_session_to_memory(session).unwrap();

    let response = service
        .search_memory(SearchMemoryRequest {
            app_name: "demo_app".to_string(),
            user_id: "user-2".to_string(),
            query: "rust".to_string(),
        })
        .unwrap();

    assert!(response.memories.is_empty());
}

#[test]
fn load_memory_tool_reads_memory_through_runner_context() -> Result<()> {
    let memory_service: Arc<dyn MemoryService> = Arc::new(InMemoryMemoryService::new());
    let mut old_session = Session::new("demo_app", "user-1", "session-old");
    old_session
        .events
        .push(text_event("event-1", "user", "I like the Rust language."));
    memory_service.add_session_to_memory(old_session)?;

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
                content: Some(text_content(Role::Model, "You like Rust.")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "Use memory when needed.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(LoadMemoryTool::new())],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::with_memory_service(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        memory_service,
    );

    let events = runner.run(
        "user-1",
        "session-new",
        text_content(Role::User, "What language do I like?"),
    )?;

    let tool_response = events[2].content.as_ref().unwrap().parts.first().unwrap();
    let Part::ToolResponse(tool_response) = tool_response else {
        panic!("expected tool response");
    };

    assert_eq!(tool_response.name, "load_memory");
    assert_eq!(
        tool_response.result["memories"][0]["text"],
        "I like the Rust language."
    );

    Ok(())
}

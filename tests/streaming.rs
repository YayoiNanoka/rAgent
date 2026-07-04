use std::time::SystemTime;

use r_agent::{
    Result,
    agent::CustomAgent,
    content::{Content, Part, Role},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn text_event(invocation_id: &str, author: &str, text: &str, partial: bool) -> Event {
    Event {
        id: format!("{author}-{text}"),
        invocation_id: invocation_id.to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: SystemTime::now(),
        content: Some(text_content(Role::Model, text)),
        actions: EventActions::default(),
        partial,
    }
}

#[test]
fn runner_stream_yields_partial_events_without_persisting_them() -> Result<()> {
    let agent = CustomAgent::new("assistant", "Streams events.", |ctx| {
        Ok(vec![
            text_event(&ctx.invocation_id, "assistant", "Hel", true),
            text_event(&ctx.invocation_id, "assistant", "Hello", false),
        ])
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run_stream("user-1", "session-1", text_content(Role::User, "hello"))
        .collect::<Result<Vec<_>>>()?;

    assert_eq!(events.len(), 3);
    assert!(!events[0].partial);
    assert!(events[1].partial);
    assert!(!events[2].partial);

    let session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")?;
    assert_eq!(session.events.len(), 2);
    assert_eq!(session.events[0].author, "user");
    assert_eq!(session.events[1].content, events[2].content);

    Ok(())
}

#[test]
fn runner_run_collects_stream_for_non_streaming_callers() -> Result<()> {
    let agent = CustomAgent::new("assistant", "Streams events.", |ctx| {
        Ok(vec![
            text_event(&ctx.invocation_id, "assistant", "Hel", true),
            text_event(&ctx.invocation_id, "assistant", "Hello", false),
        ])
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let events = runner.run("user-1", "session-1", text_content(Role::User, "hello"))?;

    assert_eq!(events.len(), 3);
    assert!(events[1].partial);
    assert!(!events[2].partial);

    Ok(())
}

#[test]
fn llm_agent_turns_streaming_model_responses_into_partial_and_final_events() -> Result<()> {
    let model = FakeModel::new_stream(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(text_content(Role::Model, "Hel")),
                partial: true,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(text_content(Role::Model, "Hello")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A streaming assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You stream.".to_string(),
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
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run_stream("user-1", "session-1", text_content(Role::User, "hello"))
        .collect::<Result<Vec<_>>>()?;

    assert_eq!(events.len(), 3);
    assert!(events[1].partial);
    assert!(!events[2].partial);

    let session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")?;
    assert_eq!(session.events.len(), 2);
    assert_eq!(session.events[1].content, events[2].content);

    Ok(())
}

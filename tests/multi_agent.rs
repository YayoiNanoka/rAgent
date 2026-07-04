use std::{sync::Arc, time::SystemTime};

use serde_json::json;

use r_agent::{
    agent::{CustomAgent, find_agent},
    content::{Content, Part, Role, ToolCall},
    event::{Event, EventActions, EventKind},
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

fn text_event(invocation_id: &str, author: &str, text: &str) -> Event {
    Event {
        id: format!("{author}-event"),
        invocation_id: invocation_id.to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: SystemTime::now(),
        content: Some(text_content(Role::Model, text)),
        actions: EventActions::default(),
        partial: false,
    }
}

fn transfer_event(invocation_id: &str, author: &str, target: &str) -> Event {
    let mut event = text_event(invocation_id, author, "transfer");
    event.actions.transfer_to_agent = Some(target.to_string());
    event
}

fn transfer_tool_call_content(target: &str) -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: "transfer_to_agent".to_string(),
            args: json!({ "agent_name": target }),
        })],
    }
}

#[test]
fn finds_agent_by_name_in_agent_tree() {
    let child = CustomAgent::new("child_agent", "Child agent.", |_| Ok(Vec::new()));
    let root = CustomAgent::new("root_agent", "Root agent.", |_| Ok(Vec::new()))
        .with_sub_agent(Box::new(child));

    assert_eq!(
        find_agent(&root, "child_agent").map(|agent| agent.name()),
        Some("child_agent")
    );
    assert!(find_agent(&root, "missing_agent").is_none());
}

#[test]
fn runner_continues_with_target_agent_after_transfer_action() {
    let root = CustomAgent::new("root_agent", "Root agent.", |ctx| {
        Ok(vec![transfer_event(
            &ctx.invocation_id,
            "root_agent",
            "child_agent",
        )])
    })
    .with_sub_agent(Box::new(CustomAgent::new(
        "child_agent",
        "Child agent.",
        |ctx| {
            Ok(vec![text_event(
                &ctx.invocation_id,
                "child_agent",
                "child response",
            )])
        },
    )));
    let runner = Runner::new(
        "demo_app",
        Box::new(root),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "route this"),
        )
        .unwrap();

    assert_eq!(events.len(), 3);
    assert_eq!(events[0].kind(), EventKind::UserMessage);
    assert_eq!(events[1].author, "root_agent");
    assert_eq!(
        events[1].actions.transfer_to_agent.as_deref(),
        Some("child_agent")
    );
    assert_eq!(events[2].author, "child_agent");

    let follow_up_events = runner
        .run("user-1", "session-1", text_content(Role::User, "continue"))
        .unwrap();

    assert_eq!(follow_up_events.len(), 2);
    assert_eq!(follow_up_events[0].kind(), EventKind::UserMessage);
    assert_eq!(follow_up_events[1].author, "child_agent");

    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    let authors = stored_session
        .events
        .iter()
        .map(|event| event.author.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        authors,
        vec!["user", "root_agent", "child_agent", "user", "child_agent"]
    );
}

#[test]
fn llm_agent_can_transfer_to_sub_agent_through_transfer_tool() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(transfer_tool_call_content("child_agent")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let child = CustomAgent::new("child_agent", "Child agent.", |ctx| {
        Ok(vec![text_event(
            &ctx.invocation_id,
            "child_agent",
            "child response",
        )])
    });
    let root = LlmAgent::new(LlmAgentConfig {
        name: "root_agent".to_string(),
        description: "Root agent.".to_string(),
        global_instruction: None,
        system_prompt: "Route to a sub agent when useful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: vec![Arc::new(child)],
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(root),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "route this"),
        )
        .unwrap();

    assert_eq!(events.len(), 4);
    assert_eq!(events[1].kind(), EventKind::ModelToolCall);
    assert_eq!(events[2].kind(), EventKind::ToolResponse);
    assert_eq!(
        events[2].actions.transfer_to_agent.as_deref(),
        Some("child_agent")
    );
    assert_eq!(events[3].author, "child_agent");
    assert_eq!(
        model_handle.requests()[0].tools[0].name,
        "transfer_to_agent"
    );
}

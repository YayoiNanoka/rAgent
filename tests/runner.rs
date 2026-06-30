use std::{
    sync::{Arc, Mutex},
    time::UNIX_EPOCH,
};

use r_agent::{
    agent::{CustomAgent, InvocationContext},
    content::{Content, Part, Role},
    event::{Event, EventActions},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn model_event(invocation_id: &str, text: &str, partial: bool) -> Event {
    Event {
        id: format!("{invocation_id}-model"),
        invocation_id: invocation_id.to_string(),
        branch: None,
        author: "echo_agent".to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(text_content(Role::Model, text)),
        actions: EventActions::default(),
        partial,
    }
}

#[test]
fn runner_auto_creates_session_persists_user_event_and_agent_response() {
    let captured_context = Arc::new(Mutex::new(None::<InvocationContext>));
    let captured_context_for_agent = Arc::clone(&captured_context);

    let agent = CustomAgent::new("echo_agent", "Echoes a fixed response.", move |ctx| {
        *captured_context_for_agent
            .lock()
            .expect("context lock poisoned") = Some(ctx.clone());
        Ok(vec![model_event(
            &ctx.invocation_id,
            "hello from agent",
            false,
        )])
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
    assert_eq!(
        run_events[0].content,
        Some(text_content(Role::User, "hello"))
    );
    assert_eq!(run_events[1].author, "echo_agent");
    assert_eq!(
        run_events[1].content,
        Some(text_content(Role::Model, "hello from agent"))
    );

    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(stored_session.events, run_events);

    let ctx = captured_context.lock().expect("context lock poisoned");
    let ctx = ctx.as_ref().unwrap();
    assert_eq!(ctx.app_name, "demo_app");
    assert_eq!(ctx.user_id, "user-1");
    assert_eq!(ctx.session_id, "session-1");
    assert_eq!(ctx.agent_name, "echo_agent");
    assert_eq!(ctx.user_input, text_content(Role::User, "hello"));
    assert_eq!(ctx.session_snapshot.events.len(), 1);
    assert_eq!(
        ctx.session_snapshot.events[0].content,
        Some(text_content(Role::User, "hello"))
    );
}

#[test]
fn runner_returns_partial_agent_events_without_persisting_them() {
    let agent = CustomAgent::new("echo_agent", "Returns a partial response.", |ctx| {
        Ok(vec![model_event(
            &ctx.invocation_id,
            "partial response",
            true,
        )])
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
    assert!(run_events[1].partial);

    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(stored_session.events.len(), 1);
    assert_eq!(stored_session.events[0], run_events[0]);
}

#[test]
fn runner_errors_when_session_is_missing_and_auto_create_is_disabled() {
    let agent = CustomAgent::new("echo_agent", "Should not run.", |_ctx| {
        Ok(Vec::<Event>::new())
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        false,
    );

    let err = runner
        .run(
            "user-1",
            "missing-session",
            text_content(Role::User, "hello"),
        )
        .unwrap_err();

    assert_eq!(err.to_string(), "session not found");
}

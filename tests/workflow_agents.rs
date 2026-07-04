use std::{sync::Arc, time::SystemTime};

use r_agent::{
    agent::{Agent, CustomAgent, InvocationContext},
    artifact::ArtifactFacade,
    content::{Content, Part, Role},
    event::{Event, EventActions},
    memory::MemoryFacade,
    plugin::PluginManager,
    session::Session,
    telemetry::NoopTelemetry,
    workflow::{LoopAgent, SequentialAgent},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn text_event(invocation_id: &str, author: &str, text: &str) -> Event {
    Event {
        id: format!("{author}-{text}"),
        invocation_id: invocation_id.to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: SystemTime::now(),
        content: Some(text_content(Role::Model, text)),
        actions: EventActions::default(),
        partial: false,
    }
}

fn context() -> InvocationContext {
    InvocationContext {
        app_name: "demo_app".to_string(),
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        session_snapshot: Session::new("demo_app", "user-1", "session-1"),
        agent_name: "workflow".to_string(),
        parent_agent_name: None,
        peer_agent_names: Vec::new(),
        user_input: text_content(Role::User, "run workflow"),
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
        plugin_manager: PluginManager::default(),
        telemetry: Arc::new(NoopTelemetry::new()),
    }
}

fn event_agent(name: &'static str) -> Box<dyn Agent> {
    Box::new(CustomAgent::new(name, "Test agent.", move |ctx| {
        Ok(vec![text_event(&ctx.invocation_id, name, "done")])
    }))
}

#[test]
fn sequential_agent_runs_sub_agents_in_order() {
    let agent = SequentialAgent::new(
        "sequence",
        "Runs agents in order.",
        vec![
            event_agent("agent_a"),
            event_agent("agent_b"),
            event_agent("agent_c"),
        ],
    );

    let events = agent.run(context()).unwrap();

    let authors = events
        .iter()
        .map(|event| event.author.as_str())
        .collect::<Vec<_>>();
    assert_eq!(authors, vec!["agent_a", "agent_b", "agent_c"]);
}

#[test]
fn sequential_agent_updates_snapshot_between_sub_agents() {
    let agent = SequentialAgent::new(
        "sequence",
        "Runs agents in order.",
        vec![
            event_agent("agent_a"),
            Box::new(CustomAgent::new("agent_b", "Reads history.", |ctx| {
                Ok(vec![text_event(
                    &ctx.invocation_id,
                    "agent_b",
                    &ctx.session_snapshot.events.len().to_string(),
                )])
            })),
        ],
    );

    let events = agent.run(context()).unwrap();

    assert_eq!(events[1].content, Some(text_content(Role::Model, "1")));
}

#[test]
fn loop_agent_stops_after_max_iterations() {
    let agent = LoopAgent::new(
        "loop",
        "Loops agents.",
        2,
        vec![event_agent("agent_a"), event_agent("agent_b")],
    );

    let events = agent.run(context()).unwrap();

    let authors = events
        .iter()
        .map(|event| event.author.as_str())
        .collect::<Vec<_>>();
    assert_eq!(authors, vec!["agent_a", "agent_b", "agent_a", "agent_b"]);
}

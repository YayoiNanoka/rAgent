use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use r_agent::{
    Result,
    agent::{CustomAgent, InvocationContext},
    content::{Content, Part, Role},
    event::Event,
    plugin::{Plugin, PluginManager},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn text_from_content(content: &Content) -> &str {
    let Part::Text(text) = content.parts.first().unwrap() else {
        panic!("expected text part");
    };
    text
}

struct RewriteUserMessagePlugin;

impl Plugin for RewriteUserMessagePlugin {
    fn name(&self) -> &str {
        "rewrite_user_message"
    }

    fn on_user_message(&self, _ctx: &InvocationContext, content: &mut Content) -> Result<()> {
        content.parts = vec![Part::Text("rewritten question".to_string())];
        Ok(())
    }
}

#[test]
fn plugin_can_modify_user_message_before_it_is_persisted() {
    let plugin_manager = PluginManager::new(vec![Arc::new(RewriteUserMessagePlugin)]).unwrap();
    let agent = CustomAgent::new("assistant", "Echoes user input.", |ctx| {
        Ok(vec![Event {
            id: "event-agent".to_string(),
            invocation_id: ctx.invocation_id.clone(),
            branch: None,
            author: "assistant".to_string(),
            timestamp: std::time::SystemTime::now(),
            content: Some(text_content(
                Role::Model,
                text_from_content(&ctx.user_input),
            )),
            actions: Default::default(),
            partial: false,
        }])
    });
    let mut runner = Runner::with_plugin_manager(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        plugin_manager,
    );

    let events = runner
        .run("user-1", "session-1", text_content(Role::User, "original"))
        .unwrap();

    assert_eq!(
        events[0].content.as_ref().map(text_from_content),
        Some("rewritten question")
    );
    assert_eq!(
        events[1].content.as_ref().map(text_from_content),
        Some("rewritten question")
    );

    let session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(
        session.events[0].content.as_ref().map(text_from_content),
        Some("rewritten question")
    );
}

struct BeforeRunPlugin;

impl Plugin for BeforeRunPlugin {
    fn name(&self) -> &str {
        "before_run"
    }

    fn before_run(&self, _ctx: &InvocationContext) -> Result<Option<Content>> {
        Ok(Some(text_content(Role::Model, "early response")))
    }
}

#[test]
fn plugin_can_end_run_before_agent_executes() {
    let calls = Arc::new(AtomicUsize::new(0));
    let plugin_manager = PluginManager::new(vec![Arc::new(BeforeRunPlugin)]).unwrap();
    let calls_for_agent = Arc::clone(&calls);
    let agent = CustomAgent::new("assistant", "Should not run.", move |_| {
        calls_for_agent.fetch_add(1, Ordering::Relaxed);
        Ok(vec![])
    });
    let mut runner = Runner::with_plugin_manager(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        plugin_manager,
    );

    let events = runner
        .run("user-1", "session-1", text_content(Role::User, "hello"))
        .unwrap();

    assert_eq!(calls.load(Ordering::Relaxed), 0);
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].author, "assistant");
    assert_eq!(
        events[1].content.as_ref().map(text_from_content),
        Some("early response")
    );
}

struct ModifyEventPlugin;

impl Plugin for ModifyEventPlugin {
    fn name(&self) -> &str {
        "modify_event"
    }

    fn on_event(&self, _ctx: &InvocationContext, event: &mut Event) -> Result<()> {
        if event.author == "assistant" {
            event.content = Some(text_content(Role::Model, "modified event"));
        }
        Ok(())
    }
}

#[test]
fn plugin_can_modify_event_before_return_and_persist() {
    let plugin_manager = PluginManager::new(vec![Arc::new(ModifyEventPlugin)]).unwrap();
    let agent = CustomAgent::new("assistant", "Returns an event.", |ctx| {
        Ok(vec![Event {
            id: "event-agent".to_string(),
            invocation_id: ctx.invocation_id.clone(),
            branch: None,
            author: "assistant".to_string(),
            timestamp: std::time::SystemTime::now(),
            content: Some(text_content(Role::Model, "original event")),
            actions: Default::default(),
            partial: false,
        }])
    });
    let mut runner = Runner::with_plugin_manager(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        plugin_manager,
    );

    let events = runner
        .run("user-1", "session-1", text_content(Role::User, "hello"))
        .unwrap();
    let session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();

    assert_eq!(
        events[1].content.as_ref().map(text_from_content),
        Some("modified event")
    );
    assert_eq!(
        session.events[1].content.as_ref().map(text_from_content),
        Some("modified event")
    );
}

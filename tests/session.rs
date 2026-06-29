use std::time::UNIX_EPOCH;

use r_agent::{
    content::{Content, Part, Role},
    event::{Event, EventActions},
    session::{InMemorySessionService, SessionService},
};
use serde_json::{Map, Value, json};

fn text_event(id: &str, author: &str, role: Role, text: &str) -> Event {
    Event {
        id: id.to_string(),
        invocation_id: "invocation-1".to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(Content {
            role,
            parts: vec![Part::Text(text.to_string())],
        }),
        actions: EventActions::default(),
        partial: false,
    }
}

#[test]
fn creates_and_gets_empty_session() {
    let mut service = InMemorySessionService::new();

    let created = service
        .create("weather_app", "user-1", "session-1")
        .unwrap();
    let loaded = service.get("weather_app", "user-1", "session-1").unwrap();

    assert_eq!(created, loaded);
    assert_eq!(loaded.app_name, "weather_app");
    assert_eq!(loaded.user_id, "user-1");
    assert_eq!(loaded.id, "session-1");
    assert!(loaded.events.is_empty());
    assert!(loaded.state.is_empty());
}

#[test]
fn lists_sessions_for_app_and_user() {
    let mut service = InMemorySessionService::new();
    service
        .create("weather_app", "user-1", "session-1")
        .unwrap();
    service
        .create("weather_app", "user-1", "session-2")
        .unwrap();
    service
        .create("weather_app", "user-2", "session-3")
        .unwrap();
    service.create("coding_app", "user-1", "session-4").unwrap();

    let sessions = service.list("weather_app", "user-1").unwrap();
    let ids = sessions
        .iter()
        .map(|session| session.id.as_str())
        .collect::<Vec<_>>();

    assert_eq!(ids, vec!["session-1", "session-2"]);
}

#[test]
fn deletes_session() {
    let mut service = InMemorySessionService::new();
    service
        .create("weather_app", "user-1", "session-1")
        .unwrap();

    service
        .delete("weather_app", "user-1", "session-1")
        .unwrap();

    let err = service
        .get("weather_app", "user-1", "session-1")
        .unwrap_err();
    assert_eq!(err.to_string(), "session not found");
}

#[test]
fn appends_user_and_model_events_in_order() {
    let mut service = InMemorySessionService::new();
    service
        .create("weather_app", "user-1", "session-1")
        .unwrap();

    let user_event = text_event("event-1", "user", Role::User, "Shanghai weather?");
    let model_event = text_event("event-2", "weather_agent", Role::Model, "It is sunny.");

    service
        .append_event("weather_app", "user-1", "session-1", user_event.clone())
        .unwrap();
    service
        .append_event("weather_app", "user-1", "session-1", model_event.clone())
        .unwrap();

    let loaded = service.get("weather_app", "user-1", "session-1").unwrap();
    assert_eq!(loaded.events, vec![user_event, model_event]);
}

#[test]
fn append_event_merges_state_delta() {
    let mut service = InMemorySessionService::new();
    service
        .create("weather_app", "user-1", "session-1")
        .unwrap();

    let mut state_delta = Map::new();
    state_delta.insert("city".to_string(), json!("Shanghai"));
    state_delta.insert("temperature".to_string(), json!(30));

    let mut event = text_event("event-1", "weather_agent", Role::Model, "State updated.");
    event.actions.state_delta = state_delta;

    service
        .append_event("weather_app", "user-1", "session-1", event)
        .unwrap();

    let loaded = service.get("weather_app", "user-1", "session-1").unwrap();
    assert_eq!(
        loaded.state.get("city"),
        Some(&Value::String("Shanghai".to_string()))
    );
    assert_eq!(loaded.state.get("temperature"), Some(&json!(30)));
}

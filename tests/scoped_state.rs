use std::time::SystemTime;

use serde_json::json;

use r_agent::{
    event::{Event, EventActions},
    session::{
        APP_STATE_PREFIX, InMemorySessionService, SESSION_STATE_PREFIX, SessionService,
        TEMP_STATE_PREFIX, USER_STATE_PREFIX,
    },
};

fn event_with_delta(id: &str, state_delta: Vec<(&str, serde_json::Value)>) -> Event {
    let mut actions = EventActions::default();
    for (key, value) in state_delta {
        actions.state_delta.insert(key.to_string(), value);
    }

    Event {
        id: id.to_string(),
        invocation_id: "invocation-1".to_string(),
        branch: None,
        author: "agent".to_string(),
        timestamp: SystemTime::now(),
        content: None,
        actions,
        partial: false,
    }
}

#[test]
fn app_state_is_shared_across_users_and_sessions() {
    let service = InMemorySessionService::new();
    service.create("app", "user-1", "s1").unwrap();
    service.create("app", "user-2", "s2").unwrap();

    service
        .append_event(
            "app",
            "user-1",
            "s1",
            event_with_delta("event-1", vec![("app:timezone", json!("UTC"))]),
        )
        .unwrap();

    let session = service.get("app", "user-2", "s2").unwrap();

    assert_eq!(session.state.get("app:timezone"), Some(&json!("UTC")));
}

#[test]
fn user_state_is_shared_only_for_same_user() {
    let service = InMemorySessionService::new();
    service.create("app", "user-1", "s1").unwrap();
    service.create("app", "user-1", "s2").unwrap();
    service.create("app", "user-2", "s3").unwrap();

    service
        .append_event(
            "app",
            "user-1",
            "s1",
            event_with_delta("event-1", vec![("user:name", json!("Yayoi"))]),
        )
        .unwrap();

    let same_user = service.get("app", "user-1", "s2").unwrap();
    let other_user = service.get("app", "user-2", "s3").unwrap();

    assert_eq!(same_user.state.get("user:name"), Some(&json!("Yayoi")));
    assert_eq!(other_user.state.get("user:name"), None);
}

#[test]
fn temp_state_is_not_persisted_to_state_or_event_delta() {
    let service = InMemorySessionService::new();
    service.create("app", "user-1", "s1").unwrap();

    service
        .append_event(
            "app",
            "user-1",
            "s1",
            event_with_delta(
                "event-1",
                vec![
                    ("temp:scratch", json!("discard")),
                    ("session_value", json!("keep")),
                ],
            ),
        )
        .unwrap();

    let session = service.get("app", "user-1", "s1").unwrap();

    assert_eq!(session.state.get("temp:scratch"), None);
    assert_eq!(session.state.get("session_value"), Some(&json!("keep")));
    assert!(
        !session.events[0]
            .actions
            .state_delta
            .contains_key("temp:scratch")
    );
}

#[test]
fn state_prefix_constants_match_google_adk_style() {
    assert_eq!(APP_STATE_PREFIX, "app:");
    assert_eq!(USER_STATE_PREFIX, "user:");
    assert_eq!(TEMP_STATE_PREFIX, "temp:");
    assert_eq!(SESSION_STATE_PREFIX, "");
}

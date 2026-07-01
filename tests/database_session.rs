use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::json;

use r_agent::{
    event::{Event, EventActions},
    session::{DatabaseSessionService, SessionService, SqliteSessionStore},
};

fn sqlite_path() -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "r_agent_session_{}.sqlite",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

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
        timestamp: SystemTime::UNIX_EPOCH,
        content: None,
        actions,
        partial: false,
    }
}

#[test]
fn database_session_service_persists_events_and_state() {
    let path = sqlite_path();
    let service = DatabaseSessionService::new(SqliteSessionStore::open(&path).unwrap())
        .unwrap();
    service.create("app", "user-1", "session-1").unwrap();
    service
        .append_event(
            "app",
            "user-1",
            "session-1",
            event_with_delta("event-1", vec![("answer", json!(42))]),
        )
        .unwrap();
    drop(service);

    let reopened = DatabaseSessionService::new(SqliteSessionStore::open(&path).unwrap())
        .unwrap();
    let session = reopened.get("app", "user-1", "session-1").unwrap();

    assert_eq!(session.events.len(), 1);
    assert_eq!(session.events[0].id, "event-1");
    assert_eq!(session.state.get("answer"), Some(&json!(42)));

    fs::remove_file(path).unwrap();
}

#[test]
fn database_session_service_applies_scoped_state_and_discards_temp_state() {
    let path = sqlite_path();
    let service = DatabaseSessionService::new(SqliteSessionStore::open(&path).unwrap())
        .unwrap();
    service.create("app", "user-1", "s1").unwrap();
    service.create("app", "user-2", "s2").unwrap();
    service
        .append_event(
            "app",
            "user-1",
            "s1",
            event_with_delta(
                "event-1",
                vec![
                    ("app:timezone", json!("UTC")),
                    ("user:name", json!("Yayoi")),
                    ("temp:scratch", json!("discard")),
                ],
            ),
        )
        .unwrap();

    let same_user = service.get("app", "user-1", "s1").unwrap();
    let other_user = service.get("app", "user-2", "s2").unwrap();

    assert_eq!(same_user.state.get("app:timezone"), Some(&json!("UTC")));
    assert_eq!(same_user.state.get("user:name"), Some(&json!("Yayoi")));
    assert_eq!(same_user.state.get("temp:scratch"), None);
    assert_eq!(other_user.state.get("app:timezone"), Some(&json!("UTC")));
    assert_eq!(other_user.state.get("user:name"), None);
    assert!(!same_user.events[0]
        .actions
        .state_delta
        .contains_key("temp:scratch"));

    fs::remove_file(path).unwrap();
}

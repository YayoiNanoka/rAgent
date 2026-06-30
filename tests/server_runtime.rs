use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use r_agent::{
    agent::{CustomAgent, InvocationContext},
    content::{Content, Part, Role},
    event::{Event, EventActions},
    runner::Runner,
    server::{
        ContentDto, CreateSessionRequest, EventResponse, PartDto, SendMessageRequest, ServerState,
        router,
    },
    session::InMemorySessionService,
};
use std::time::{SystemTime, UNIX_EPOCH};
use tower::ServiceExt;

#[test]
fn event_response_preserves_partial_and_text_content() {
    let event = Event {
        id: "event-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        branch: None,
        author: "agent".to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(Content {
            role: Role::Model,
            parts: vec![Part::Text("hello".to_string())],
        }),
        actions: EventActions::default(),
        partial: true,
    };

    let dto = EventResponse::from_event(&event);

    assert_eq!(dto.id, "event-1");
    assert_eq!(dto.invocation_id, "invocation-1");
    assert_eq!(dto.author, "agent");
    assert!(dto.partial);
    assert_eq!(dto.timestamp, "1970-01-01T00:00:00+00:00");
    assert_eq!(
        dto.content,
        Some(ContentDto {
            role: "model".to_string(),
            parts: vec![PartDto::Text {
                text: "hello".to_string()
            }]
        })
    );
}

#[tokio::test]
async fn create_session_endpoint_creates_session() {
    let app = test_app();
    let body = serde_json::to_vec(&CreateSessionRequest {
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
    })
    .unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/sessions")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn send_message_endpoint_returns_events() {
    let app = test_app();
    let body = message_body();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/messages")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn list_session_events_endpoint_returns_persisted_events() {
    let app = test_app();
    let body = message_body();

    let post_response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/messages")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(post_response.status(), StatusCode::OK);

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/sessions/user-1/session-1/events")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn stream_message_endpoint_returns_event_based_sse() {
    let app = streaming_test_app();
    let body = message_body();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/messages/stream")
                .header("content-type", "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let body = String::from_utf8(body.to_vec()).unwrap();

    assert!(body.contains("event: event"));
    assert!(body.contains("\"partial\":true"));
    assert!(body.contains("\"partial\":false"));
}

fn test_app() -> axum::Router {
    let agent = CustomAgent::new("echo", "echo agent", |ctx: InvocationContext| {
        Ok(vec![Event {
            id: "agent-event".to_string(),
            invocation_id: ctx.invocation_id.clone(),
            branch: None,
            author: ctx.agent_name.clone(),
            timestamp: SystemTime::UNIX_EPOCH,
            content: Some(Content {
                role: Role::Model,
                parts: vec![Part::Text("pong".to_string())],
            }),
            actions: EventActions::default(),
            partial: false,
        }])
    });
    let runner = Runner::new(
        "test_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );
    router(ServerState::new(runner))
}

fn streaming_test_app() -> axum::Router {
    let agent = CustomAgent::new("streamer", "streaming agent", |ctx: InvocationContext| {
        Ok(vec![
            Event {
                id: "partial-event".to_string(),
                invocation_id: ctx.invocation_id.clone(),
                branch: None,
                author: ctx.agent_name.clone(),
                timestamp: SystemTime::UNIX_EPOCH,
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("hel".to_string())],
                }),
                actions: EventActions::default(),
                partial: true,
            },
            Event {
                id: "final-event".to_string(),
                invocation_id: ctx.invocation_id.clone(),
                branch: None,
                author: ctx.agent_name.clone(),
                timestamp: SystemTime::UNIX_EPOCH,
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("hello".to_string())],
                }),
                actions: EventActions::default(),
                partial: false,
            },
        ])
    });
    let runner = Runner::new(
        "test_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );
    router(ServerState::new(runner))
}

fn message_body() -> Vec<u8> {
    serde_json::to_vec(&SendMessageRequest {
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        message: ContentDto {
            role: "user".to_string(),
            parts: vec![PartDto::Text {
                text: "ping".to_string(),
            }],
        },
    })
    .unwrap()
}

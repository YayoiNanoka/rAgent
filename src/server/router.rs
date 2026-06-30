use axum::{
    Json, Router,
    extract::{Path, State},
    response::sse::{Event as SseEvent, Sse},
    routing::{get, post},
};
use futures_util::StreamExt;
use serde::Serialize;
use serde_json::json;
use std::convert::Infallible;

use crate::session::SessionService;

use super::{
    dto::{CreateSessionRequest, EventResponse, SendMessageRequest},
    error::ServerError,
    state::ServerState,
};

pub fn router<S>(state: ServerState<S>) -> Router
where
    S: SessionService + 'static,
{
    Router::new()
        .route("/sessions", post(create_session::<S>))
        .route("/messages", post(send_message::<S>))
        .route("/messages/stream", post(stream_message::<S>))
        .route(
            "/sessions/:user_id/:session_id/events",
            get(list_session_events::<S>),
        )
        .with_state(state)
}

async fn create_session<S>(
    State(state): State<ServerState<S>>,
    Json(request): Json<CreateSessionRequest>,
) -> Result<Json<EventListResponse>, ServerError>
where
    S: SessionService + 'static,
{
    state.runner.session_service.create(
        &state.runner.app_name,
        &request.user_id,
        &request.session_id,
    )?;
    Ok(Json(EventListResponse { events: vec![] }))
}

async fn send_message<S>(
    State(state): State<ServerState<S>>,
    Json(request): Json<SendMessageRequest>,
) -> Result<Json<EventListResponse>, ServerError>
where
    S: SessionService + 'static,
{
    let events = state.runner.run(
        &request.user_id,
        &request.session_id,
        request.message.into_content(),
    )?;
    Ok(Json(EventListResponse {
        events: events.iter().map(EventResponse::from_event).collect(),
    }))
}

async fn list_session_events<S>(
    State(state): State<ServerState<S>>,
    Path((user_id, session_id)): Path<(String, String)>,
) -> Result<Json<EventListResponse>, ServerError>
where
    S: SessionService + 'static,
{
    let session = state
        .runner
        .session_service
        .get(&state.runner.app_name, &user_id, &session_id)
        .map_err(|err| ServerError::not_found(err.to_string()))?;
    Ok(Json(EventListResponse {
        events: session
            .events
            .iter()
            .map(EventResponse::from_event)
            .collect(),
    }))
}

async fn stream_message<S>(
    State(state): State<ServerState<S>>,
    Json(request): Json<SendMessageRequest>,
) -> Sse<impl futures_util::Stream<Item = Result<SseEvent, Infallible>>>
where
    S: SessionService + 'static,
{
    let runner = std::sync::Arc::clone(&state.runner);
    let user_id = request.user_id;
    let session_id = request.session_id;
    let user_input = request.message.into_content();

    let stream = async_stream::stream! {
        let mut events = runner.run_async_stream(&user_id, &session_id, user_input);
        while let Some(event) = events.next().await {
            let sse = match event {
                Ok(event) => event_sse(EventResponse::from_event(&event)),
                Err(err) => error_sse(err.to_string()),
            };
            yield Ok::<_, Infallible>(sse);
        }
    };

    Sse::new(stream)
}

#[derive(Debug, Serialize)]
pub struct EventListResponse {
    pub events: Vec<EventResponse>,
}

fn event_sse(event: EventResponse) -> SseEvent {
    SseEvent::default()
        .event("event")
        .json_data(event)
        .unwrap_or_else(|err| error_sse(format!("failed to serialize event: {err}")))
}

fn error_sse(message: String) -> SseEvent {
    SseEvent::default()
        .event("error")
        .json_data(json!({ "error": message }))
        .unwrap_or_else(|_| {
            SseEvent::default()
                .event("error")
                .data("{\"error\":\"unknown\"}")
        })
}

use std::time::UNIX_EPOCH;

use r_agent::{
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::{Event, EventActions, EventKind},
    model::{LlmRequest, LlmResponse},
};
use serde_json::json;

fn event_with_parts(parts: Vec<Part>) -> Event {
    event_with_role_and_parts(Role::Model, parts)
}

fn event_with_role_and_parts(role: Role, parts: Vec<Part>) -> Event {
    Event {
        id: "event-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        branch: None,
        author: "agent".to_string(),
        timestamp: UNIX_EPOCH,
        content: Some(Content { role, parts }),
        actions: EventActions::default(),
        partial: false,
    }
}

#[test]
fn content_can_hold_text_tool_calls_and_tool_responses() {
    let call = ToolCall {
        id: "call-1".to_string(),
        name: "get_weather".to_string(),
        args: json!({ "city": "Shanghai" }),
    };
    let response = ToolResponse {
        call_id: "call-1".to_string(),
        name: "get_weather".to_string(),
        result: json!({ "temperature": 30, "condition": "sunny" }),
    };

    let content = Content {
        role: Role::Model,
        parts: vec![
            Part::Text("Checking the weather.".to_string()),
            Part::ToolCall(call.clone()),
            Part::ToolResponse(response.clone()),
        ],
    };

    assert_eq!(content.role, Role::Model);
    assert_eq!(
        content.parts[0],
        Part::Text("Checking the weather.".to_string())
    );
    assert_eq!(content.parts[1], Part::ToolCall(call));
    assert_eq!(content.parts[2], Part::ToolResponse(response));
}

#[test]
fn llm_request_and_response_use_content_as_the_model_boundary() {
    let user_content = Content {
        role: Role::User,
        parts: vec![Part::Text("Hello".to_string())],
    };
    let model_content = Content {
        role: Role::Model,
        parts: vec![Part::Text("Hi".to_string())],
    };

    let request = LlmRequest {
        model: "fake-model".to_string(),
        system_prompt: Some("You are helpful.".to_string()),
        contents: vec![user_content.clone()],
        tools: Vec::new(),
        generate_content_config: None,
        output_schema: None,
    };
    let response = LlmResponse {
        content: Some(model_content.clone()),
        partial: false,
        usage: None,
        metadata: None,
    };

    assert_eq!(request.model, "fake-model");
    assert_eq!(request.system_prompt, Some("You are helpful.".to_string()));
    assert_eq!(request.contents, vec![user_content]);
    assert!(request.tools.is_empty());
    assert_eq!(response.content, Some(model_content));
    assert!(!response.partial);
}

#[test]
fn text_event_is_final_response() {
    let event = event_with_parts(vec![Part::Text("Final answer.".to_string())]);

    assert!(event.is_final_response());
}

#[test]
fn partial_event_is_not_final_response() {
    let mut event = event_with_parts(vec![Part::Text("Partial answer.".to_string())]);
    event.partial = true;

    assert!(!event.is_final_response());
}

#[test]
fn event_with_tool_call_is_not_final_response() {
    let event = event_with_parts(vec![Part::ToolCall(ToolCall {
        id: "call-1".to_string(),
        name: "get_weather".to_string(),
        args: json!({ "city": "Shanghai" }),
    })]);

    assert!(!event.is_final_response());
}

#[test]
fn event_with_tool_response_is_not_final_response() {
    let event = event_with_parts(vec![Part::ToolResponse(ToolResponse {
        call_id: "call-1".to_string(),
        name: "get_weather".to_string(),
        result: json!({ "temperature": 30 }),
    })]);

    assert!(!event.is_final_response());
}

#[test]
fn skip_summarization_event_is_final_response() {
    let mut event = event_with_parts(vec![Part::ToolResponse(ToolResponse {
        call_id: "call-1".to_string(),
        name: "get_weather".to_string(),
        result: json!({ "temperature": 30 }),
    })]);
    event.actions.skip_summarization = true;

    assert!(event.is_final_response());
}

#[test]
fn event_kind_identifies_user_message() {
    let event = event_with_role_and_parts(Role::User, vec![Part::Text("Hello".to_string())]);

    assert_eq!(event.kind(), EventKind::UserMessage);
}

#[test]
fn event_kind_identifies_model_tool_call() {
    let event = event_with_parts(vec![Part::ToolCall(ToolCall {
        id: "call-1".to_string(),
        name: "get_weather".to_string(),
        args: json!({ "city": "Shanghai" }),
    })]);

    assert_eq!(event.kind(), EventKind::ModelToolCall);
}

#[test]
fn event_kind_identifies_tool_response() {
    let event = event_with_role_and_parts(
        Role::Tool,
        vec![Part::ToolResponse(ToolResponse {
            call_id: "call-1".to_string(),
            name: "get_weather".to_string(),
            result: json!({ "temperature": 30 }),
        })],
    );

    assert_eq!(event.kind(), EventKind::ToolResponse);
}

#[test]
fn event_kind_identifies_model_response() {
    let event = event_with_parts(vec![Part::Text("Final answer.".to_string())]);

    assert_eq!(event.kind(), EventKind::ModelResponse);
}

#[test]
fn event_kind_is_unknown_without_content() {
    let mut event = event_with_parts(vec![Part::Text("Final answer.".to_string())]);
    event.content = None;

    assert_eq!(event.kind(), EventKind::Unknown);
}

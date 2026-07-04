use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use serde_json::json;

use r_agent::{
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::EventKind,
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
    tool::{FunctionTool, REQUEST_CONFIRMATION_TOOL_NAME},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn delete_tool_call_content() -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-delete-1".to_string(),
            name: "delete_file".to_string(),
            args: json!({ "path": "/tmp/report.txt" }),
        })],
    }
}

fn confirmation_response(confirmation_call_id: String, confirmed: bool) -> Content {
    Content {
        role: Role::Tool,
        parts: vec![Part::ToolResponse(ToolResponse {
            call_id: confirmation_call_id,
            name: REQUEST_CONFIRMATION_TOOL_NAME.to_string(),
            result: json!({ "confirmed": confirmed }),
        })],
    }
}

fn confirmation_call_id(events: &[r_agent::event::Event]) -> String {
    events
        .iter()
        .flat_map(|event| {
            event
                .content
                .as_ref()
                .map(|content| content.parts.as_slice())
                .unwrap_or_default()
        })
        .find_map(|part| match part {
            Part::ToolCall(call) if call.name == REQUEST_CONFIRMATION_TOOL_NAME => {
                Some(call.id.clone())
            }
            _ => None,
        })
        .expect("confirmation request tool call should exist")
}

fn agent_with_confirmed_delete_tool(calls: Arc<AtomicUsize>, model: FakeModel) -> LlmAgent {
    let tool_calls = calls;
    let delete_tool = FunctionTool::new("delete_file", "Deletes a file.", move |_, args| {
        tool_calls.fetch_add(1, Ordering::Relaxed);
        Ok(json!({
            "deleted": true,
            "path": args["path"],
        }))
    })
    .with_confirmation("Delete this file?");

    LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(delete_tool)],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    })
}

#[test]
fn tool_request_confirmation_does_not_execute_real_action() {
    let tool_calls = Arc::new(AtomicUsize::new(0));
    let agent = agent_with_confirmed_delete_tool(
        tool_calls.clone(),
        FakeModel::new(
            "fake-model",
            LlmResponse {
                content: Some(delete_tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
        ),
    );
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "delete /tmp/report.txt"),
        )
        .unwrap();

    assert_eq!(tool_calls.load(Ordering::Relaxed), 0);
    assert_eq!(events.len(), 3);
    assert_eq!(events[1].kind(), EventKind::ModelToolCall);
    assert_eq!(events[2].kind(), EventKind::ModelToolCall);
    assert!(
        events[2]
            .actions
            .requested_tool_confirmations
            .contains_key("call-delete-1")
    );

    let request_call_id = confirmation_call_id(&events);
    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(stored_session.events, events);
    assert!(request_call_id.starts_with("confirmation-"));
}

#[test]
fn user_rejects_confirmation_returns_rejected_tool_response() {
    let tool_calls = Arc::new(AtomicUsize::new(0));
    let agent = agent_with_confirmed_delete_tool(
        tool_calls.clone(),
        FakeModel::new_sequence(
            "fake-model",
            vec![
                LlmResponse {
                    content: Some(delete_tool_call_content()),
                    partial: false,
                    usage: None,
                    metadata: None,
                },
                LlmResponse {
                    content: Some(text_content(Role::Model, "I did not delete it.")),
                    partial: false,
                    usage: None,
                    metadata: None,
                },
            ],
        ),
    );
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let first_events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "delete /tmp/report.txt"),
        )
        .unwrap();
    let confirmation_call_id = confirmation_call_id(&first_events);

    let second_events = runner
        .run(
            "user-1",
            "session-1",
            confirmation_response(confirmation_call_id, false),
        )
        .unwrap();

    assert_eq!(tool_calls.load(Ordering::Relaxed), 0);
    assert_eq!(second_events[0].content.as_ref().unwrap().role, Role::Tool);
    let Part::ToolResponse(response) = &second_events[1].content.as_ref().unwrap().parts[0] else {
        panic!("expected rejected tool response event");
    };
    assert_eq!(response.call_id, "call-delete-1");
    assert_eq!(response.name, "delete_file");
    assert_eq!(response.result["status"], json!("rejected"));
    assert_eq!(
        second_events.last().unwrap().kind(),
        EventKind::ModelResponse
    );
}

#[test]
fn user_confirms_confirmation_resumes_original_tool_call() {
    let tool_calls = Arc::new(AtomicUsize::new(0));
    let agent = agent_with_confirmed_delete_tool(
        tool_calls.clone(),
        FakeModel::new_sequence(
            "fake-model",
            vec![
                LlmResponse {
                    content: Some(delete_tool_call_content()),
                    partial: false,
                    usage: None,
                    metadata: None,
                },
                LlmResponse {
                    content: Some(text_content(Role::Model, "Deleted it.")),
                    partial: false,
                    usage: None,
                    metadata: None,
                },
            ],
        ),
    );
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let first_events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "delete /tmp/report.txt"),
        )
        .unwrap();
    let confirmation_call_id = confirmation_call_id(&first_events);

    let second_events = runner
        .run(
            "user-1",
            "session-1",
            confirmation_response(confirmation_call_id, true),
        )
        .unwrap();

    assert_eq!(tool_calls.load(Ordering::Relaxed), 1);
    let Part::ToolResponse(response) = &second_events[1].content.as_ref().unwrap().parts[0] else {
        panic!("expected executed tool response event");
    };
    assert_eq!(response.call_id, "call-delete-1");
    assert_eq!(response.name, "delete_file");
    assert_eq!(
        response.result,
        json!({ "deleted": true, "path": "/tmp/report.txt" })
    );
    assert_eq!(
        second_events.last().unwrap().kind(),
        EventKind::ModelResponse
    );
}

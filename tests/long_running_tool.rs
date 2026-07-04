use serde_json::{Value, json};

use r_agent::{
    Result,
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::EventKind,
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
    tool::{Tool, ToolContext},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn sandbox_tool_call_content() -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-sandbox-1".to_string(),
            name: "run_sandbox_job".to_string(),
            args: json!({ "command": "cargo test" }),
        })],
    }
}

fn completed_tool_response_content() -> Content {
    Content {
        role: Role::Tool,
        parts: vec![Part::ToolResponse(ToolResponse {
            call_id: "call-sandbox-1".to_string(),
            name: "run_sandbox_job".to_string(),
            result: json!({
                "status": "completed",
                "job_id": "job-123",
                "exit_code": 0,
                "stdout": "all tests passed"
            }),
        })],
    }
}

struct SandboxJobTool;

impl Tool for SandboxJobTool {
    fn name(&self) -> &str {
        "run_sandbox_job"
    }

    fn description(&self) -> &str {
        "Starts a sandbox command and returns a job id."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn is_long_running(&self) -> bool {
        true
    }

    fn run(&self, _ctx: &mut ToolContext, args: Value) -> Result<Value> {
        Ok(json!({
            "status": "pending",
            "job_id": "job-123",
            "command": args["command"]
        }))
    }
}

fn long_running_agent(model: FakeModel) -> LlmAgent {
    LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(SandboxJobTool)],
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
fn long_running_tool_pending_event_is_final_response() {
    let agent = long_running_agent(FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(sandbox_tool_call_content()),
            partial: false,
            usage: None,
            metadata: None,
        },
    ));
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
            text_content(Role::User, "run tests in sandbox"),
        )
        .unwrap();

    assert_eq!(events.len(), 3);
    assert_eq!(events[1].kind(), EventKind::ModelToolCall);
    assert_eq!(events[2].kind(), EventKind::ToolResponse);
    assert!(events[2].is_final_response());
    assert_eq!(
        events[2].actions.long_running_tool_ids,
        vec!["call-sandbox-1".to_string()]
    );

    let Part::ToolResponse(response) = &events[2].content.as_ref().unwrap().parts[0] else {
        panic!("expected pending tool response");
    };
    assert_eq!(response.call_id, "call-sandbox-1");
    assert_eq!(response.result["status"], json!("pending"));

    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(stored_session.events, events);
}

#[test]
fn later_tool_response_continues_original_agent_from_history() {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(sandbox_tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(text_content(Role::Model, "The sandbox job passed.")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let model_handle = model.clone();
    let agent = long_running_agent(model);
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
            text_content(Role::User, "run tests in sandbox"),
        )
        .unwrap();
    assert!(first_events[2].is_final_response());

    let second_events = runner
        .run("user-1", "session-1", completed_tool_response_content())
        .unwrap();

    assert_eq!(second_events.len(), 2);
    assert_eq!(second_events[0].content.as_ref().unwrap().role, Role::Tool);
    assert_eq!(second_events[1].kind(), EventKind::ModelResponse);
    assert_eq!(
        second_events[1].content.as_ref().unwrap(),
        &text_content(Role::Model, "The sandbox job passed.")
    );

    let requests = model_handle.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].contents[1], sandbox_tool_call_content());
    assert_eq!(
        requests[1].contents[2],
        first_events[2].content.clone().unwrap()
    );
    assert_eq!(requests[1].contents[3], completed_tool_response_content());
}

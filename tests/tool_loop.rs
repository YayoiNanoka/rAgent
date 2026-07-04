use serde_json::{Value, json};

use r_agent::{
    Result,
    content::{Content, Part, Role, ToolCall},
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

fn tool_call_content() -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: "get_weather".to_string(),
            args: json!({ "city": "Tokyo" }),
        })],
    }
}

struct WeatherTool;

impl Tool for WeatherTool {
    fn name(&self) -> &str {
        "get_weather"
    }

    fn description(&self) -> &str {
        "Gets the weather for a city."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        ctx.actions
            .state_delta
            .insert("last_weather_city".to_string(), args["city"].clone());
        Ok(json!({ "forecast": "sunny", "city": args["city"] }))
    }
}

#[test]
fn llm_agent_runs_tool_loop_until_final_response() {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(text_content(Role::Model, "It is sunny in Tokyo.")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let model_handle = model.clone();
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(WeatherTool)],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let run_events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "weather in Tokyo?"),
        )
        .unwrap();

    assert_eq!(run_events.len(), 4);
    assert_eq!(run_events[0].kind(), EventKind::UserMessage);
    assert_eq!(run_events[1].kind(), EventKind::ModelToolCall);
    assert_eq!(run_events[2].kind(), EventKind::ToolResponse);
    assert_eq!(run_events[3].kind(), EventKind::ModelResponse);
    assert!(run_events[3].is_final_response());

    let tool_response = run_events[2]
        .content
        .as_ref()
        .unwrap()
        .parts
        .first()
        .unwrap();
    assert_eq!(
        tool_response,
        &Part::ToolResponse(r_agent::content::ToolResponse {
            call_id: "call-1".to_string(),
            name: "get_weather".to_string(),
            result: json!({ "forecast": "sunny", "city": "Tokyo" }),
        })
    );

    let stored_session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(stored_session.events, run_events);
    assert_eq!(
        stored_session.state.get("last_weather_city"),
        Some(&json!("Tokyo"))
    );

    let requests = model_handle.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].tools.len(), 1);
    assert_eq!(requests[0].tools[0].name, "get_weather");
    assert_eq!(requests[1].contents.len(), 3);
    assert_eq!(requests[1].contents[1], tool_call_content());
    assert_eq!(
        requests[1].contents[2],
        run_events[2].content.clone().unwrap()
    );
}

#[test]
fn llm_agent_errors_when_tool_loop_exceeds_max_steps() {
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
        instruction_provider: None,
        model: Box::new(FakeModel::new(
            "fake-model",
            LlmResponse {
                content: Some(tool_call_content()),
                partial: false,
                usage: None,
                metadata: None,
            },
        )),
        generate_content_config: None,
        tools: vec![Box::new(WeatherTool)],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let err = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "weather in Tokyo?"),
        )
        .unwrap_err();

    assert_eq!(err.to_string(), "max tool steps exceeded");
}

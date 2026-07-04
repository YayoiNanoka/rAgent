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

fn tool_call_content(name: &str, args: Value) -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: format!("call-{name}"),
            name: name.to_string(),
            args,
        })],
    }
}

fn output_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "answer": { "type": "string" }
        },
        "required": ["answer"]
    })
}

struct WeatherTool;

impl Tool for WeatherTool {
    fn name(&self) -> &str {
        "get_weather"
    }

    fn description(&self) -> &str {
        "Gets weather by city."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, _ctx: &mut ToolContext, args: Value) -> Result<Value> {
        Ok(json!({ "forecast": "sunny", "city": args["city"] }))
    }
}

#[test]
fn output_schema_is_sent_to_model_and_output_key_stores_structured_result() {
    let schema = output_schema();
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, r#"{"answer":"ok"}"#)),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: Some(schema.clone()),
        output_key: Some("answer_json".to_string()),
    });
    let runner = Runner::new(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run("user-1", "session-1", text_content(Role::User, "answer"))
        .unwrap();

    assert_eq!(model_handle.requests()[0].output_schema, Some(schema));
    assert_eq!(events[1].kind(), EventKind::ModelResponse);
    assert_eq!(
        events[1].actions.state_delta.get("answer_json"),
        Some(&json!({ "answer": "ok" }))
    );

    let session = runner
        .session_service
        .get("demo_app", "user-1", "session-1")
        .unwrap();
    assert_eq!(
        session.state.get("answer_json"),
        Some(&json!({ "answer": "ok" }))
    );
}

#[test]
fn output_schema_with_tools_uses_set_model_response_fallback() {
    let schema = output_schema();
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(tool_call_content("get_weather", json!({ "city": "Tokyo" }))),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(tool_call_content(
                    "set_model_response",
                    json!({ "answer": "It is sunny in Tokyo." }),
                )),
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
        system_prompt: "Use tools when needed.".to_string(),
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
        output_schema: Some(schema.clone()),
        output_key: Some("final_answer".to_string()),
    });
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
            text_content(Role::User, "weather in Tokyo?"),
        )
        .unwrap();

    let first_request = &model_handle.requests()[0];
    assert!(first_request.output_schema.is_none());
    assert_eq!(
        first_request
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect::<Vec<_>>(),
        vec!["get_weather", "set_model_response"]
    );

    assert_eq!(events.len(), 6);
    assert_eq!(events[1].kind(), EventKind::ModelToolCall);
    assert_eq!(events[2].kind(), EventKind::ToolResponse);
    assert_eq!(events[3].kind(), EventKind::ModelToolCall);
    assert_eq!(events[4].kind(), EventKind::ToolResponse);
    assert_eq!(events[5].kind(), EventKind::ModelResponse);
    assert_eq!(
        events[4].content.as_ref().unwrap().parts[0],
        Part::ToolResponse(ToolResponse {
            call_id: "call-set_model_response".to_string(),
            name: "set_model_response".to_string(),
            result: json!({ "answer": "It is sunny in Tokyo." }),
        })
    );
    assert_eq!(
        events[5].content,
        Some(text_content(
            Role::Model,
            r#"{"answer":"It is sunny in Tokyo."}"#
        ))
    );
    assert_eq!(
        events[5].actions.state_delta.get("final_answer"),
        Some(&json!({ "answer": "It is sunny in Tokyo." }))
    );
}

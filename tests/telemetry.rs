use std::sync::Arc;

use serde_json::json;

use r_agent::{
    content::{Content, Part, Role, ToolCall},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse, ModelUsage},
    runner::Runner,
    session::InMemorySessionService,
    telemetry::{TelemetryRecord, TestTelemetry},
    tool::FunctionTool,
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

fn agent(model: FakeModel) -> LlmAgent {
    let tool = FunctionTool::new("get_weather", "Gets weather.", |_, args| {
        Ok(json!({ "forecast": "sunny", "city": args["city"] }))
    });

    LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(tool)],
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
fn noop_telemetry_does_not_affect_runner() {
    let runner = Runner::new(
        "demo_app",
        Box::new(agent(FakeModel::new(
            "fake-model",
            LlmResponse {
                content: Some(text_content(Role::Model, "hello")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ))),
        InMemorySessionService::new(),
        true,
    );

    let events = runner
        .run("user-1", "session-1", text_content(Role::User, "hello"))
        .unwrap();

    assert_eq!(events.len(), 2);
    assert_eq!(
        events[1].content.as_ref().unwrap().parts[0],
        Part::Text("hello".to_string())
    );
}

#[test]
fn test_telemetry_records_span_order_and_model_usage() {
    let telemetry = Arc::new(TestTelemetry::new());
    let runner = Runner::new(
        "demo_app",
        Box::new(agent(FakeModel::new_sequence(
            "fake-model",
            vec![
                LlmResponse {
                    content: Some(tool_call_content()),
                    partial: false,
                    usage: None,
                    metadata: None,
                },
                LlmResponse {
                    content: Some(text_content(Role::Model, "It is sunny.")),
                    partial: false,
                    usage: Some(ModelUsage {
                        prompt_tokens: 10,
                        completion_tokens: 4,
                        total_tokens: 14,
                    }),
                    metadata: None,
                },
            ],
        ))),
        InMemorySessionService::new(),
        true,
    )
    .with_telemetry(telemetry.clone());

    runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "weather in Tokyo?"),
        )
        .unwrap();

    let records = telemetry.records();
    let names = records
        .iter()
        .filter_map(|record| match record {
            TelemetryRecord::SpanStarted { name, .. } => Some(format!("start {name}")),
            TelemetryRecord::SpanEnded { name, .. } => Some(format!("end {name}")),
            TelemetryRecord::ModelUsageRecorded { name, usage, .. } => {
                Some(format!("usage {name} {}", usage.total_tokens))
            }
            TelemetryRecord::ErrorRecorded { name, error, .. } => {
                Some(format!("error {name} {error}"))
            }
        })
        .collect::<Vec<_>>();

    assert_eq!(
        names,
        vec![
            "start runner.run",
            "start agent.run",
            "start model.generate",
            "end model.generate",
            "start tool.run",
            "end tool.run",
            "start model.generate",
            "usage model.generate 14",
            "end model.generate",
            "end agent.run",
            "end runner.run",
        ]
    );
}

use futures_util::StreamExt;
use r_agent::{
    agent::{CustomAgent, InvocationContext},
    content::{Content, Part, Role},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
    tool::FunctionTool,
};
use serde_json::json;
use std::time::SystemTime;

#[tokio::test]
async fn runner_async_stream_does_not_persist_partial_events() {
    let session_service = InMemorySessionService::new();
    let service_check = session_service.clone();
    let agent = CustomAgent::new("streamer", "streamer", |ctx: InvocationContext| {
        Ok(vec![
            Event {
                id: "partial".to_string(),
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
                id: "final".to_string(),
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
    let runner = Runner::new("app", Box::new(agent), session_service, true);

    let events = runner
        .run_async_stream(
            "user",
            "session",
            Content {
                role: Role::User,
                parts: vec![Part::Text("ping".to_string())],
            },
        )
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<r_agent::Result<Vec<_>>>()
        .unwrap();

    assert_eq!(events.len(), 3);
    assert!(events[1].partial);
    let session = service_check.get("app", "user", "session").unwrap();
    assert_eq!(session.events.len(), 2);
    assert!(session.events.iter().all(|event| !event.partial));
}

#[tokio::test]
async fn llm_agent_async_stream_yields_model_partials_before_final() {
    let model = FakeModel::new_stream(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("hel".to_string())],
                }),
                partial: true,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("hello".to_string())],
                }),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "llm".to_string(),
        description: "llm".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![],
        toolsets: Vec::new(),
        sub_agents: vec![],
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new("app", Box::new(agent), InMemorySessionService::new(), true);

    let events = runner
        .run_async_stream(
            "user",
            "session",
            Content {
                role: Role::User,
                parts: vec![Part::Text("ping".to_string())],
            },
        )
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<r_agent::Result<Vec<_>>>()
        .unwrap();

    assert!(events.iter().any(|event| event.partial));
    assert!(events.iter().any(|event| event.is_final_response()));
}

#[tokio::test]
async fn async_tool_loop_waits_for_final_tool_call() {
    let model = FakeModel::new_stream(
        "fake-model",
        vec![
            LlmResponse {
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("checking".to_string())],
                }),
                partial: true,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::ToolCall(r_agent::content::ToolCall {
                        id: "call-1".to_string(),
                        name: "get_weather".to_string(),
                        args: json!({ "city": "Tokyo" }),
                    })],
                }),
                partial: false,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("Tokyo is".to_string())],
                }),
                partial: true,
                usage: None,
                metadata: None,
            },
            LlmResponse {
                content: Some(Content {
                    role: Role::Model,
                    parts: vec![Part::Text("Tokyo is sunny".to_string())],
                }),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let tool = FunctionTool::new("get_weather", "Gets weather.", |_ctx, args| {
        Ok(json!({
            "weather": "sunny",
            "city": args["city"].clone(),
        }))
    });
    let session_service = InMemorySessionService::new();
    let service_check = session_service.clone();
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "llm".to_string(),
        description: "llm".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(tool)],
        toolsets: Vec::new(),
        sub_agents: vec![],
        transfer_policy: Default::default(),
        max_steps: 4,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new("app", Box::new(agent), session_service, true);

    let events = runner
        .run_async_stream(
            "user",
            "session",
            Content {
                role: Role::User,
                parts: vec![Part::Text("weather?".to_string())],
            },
        )
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect::<r_agent::Result<Vec<_>>>()
        .unwrap();

    assert!(events.iter().any(|event| event.partial));
    assert!(events.iter().any(|event| {
        event.content.as_ref().is_some_and(|content| {
            content
                .parts
                .iter()
                .any(|part| matches!(part, Part::ToolResponse(_)))
        })
    }));
    assert!(events.iter().any(|event| {
        event.content
            == Some(Content {
                role: Role::Model,
                parts: vec![Part::Text("Tokyo is sunny".to_string())],
            })
    }));

    let session = service_check.get("app", "user", "session").unwrap();
    assert!(session.events.iter().all(|event| !event.partial));
    assert_eq!(session.events.len(), 4);
}

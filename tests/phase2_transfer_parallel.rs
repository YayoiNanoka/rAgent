use std::sync::Arc;

use serde_json::{Value, json};

use r_agent::{
    agent::{Agent, InvocationContext},
    artifact::ArtifactFacade,
    content::{Content, Part, Role, ToolCall},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig, TransferPolicy},
    memory::MemoryFacade,
    model::{FakeModel, LlmResponse},
    plugin::PluginManager,
    runner::Runner,
    session::{InMemorySessionService, Session},
    telemetry::NoopTelemetry,
    tool::{FunctionTool, ToolContext},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn context_with_relationships(
    parent_agent_name: Option<String>,
    peer_agent_names: Vec<String>,
) -> InvocationContext {
    InvocationContext {
        app_name: "demo_app".to_string(),
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        session_snapshot: Session::new("demo_app", "user-1", "session-1"),
        agent_name: "child_agent".to_string(),
        parent_agent_name,
        peer_agent_names,
        user_input: text_content(Role::User, "hello"),
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
        plugin_manager: PluginManager::default(),
        telemetry: Arc::new(NoopTelemetry::new()),
    }
}

fn tool_call_response(calls: Vec<ToolCall>) -> LlmResponse {
    LlmResponse {
        content: Some(Content {
            role: Role::Model,
            parts: calls.into_iter().map(Part::ToolCall).collect(),
        }),
        partial: false,
        usage: None,
        metadata: None,
    }
}

#[test]
fn transfer_policy_exposes_parent_and_peer_targets() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "ok")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "child_agent".to_string(),
        description: "Child agent.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: TransferPolicy {
            allow_sub_agents: false,
            allow_parent: true,
            allow_peers: true,
        },
        max_steps: 1,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });

    agent
        .run(context_with_relationships(
            Some("root_agent".to_string()),
            vec!["peer_agent".to_string()],
        ))
        .unwrap();

    let requests = model_handle.requests();
    let transfer_tool = requests[0]
        .tools
        .iter()
        .find(|tool| tool.name == "transfer_to_agent")
        .unwrap();

    assert_eq!(
        transfer_tool.input_schema.as_ref().unwrap()["properties"]["agent_name"]["enum"],
        json!(["root_agent", "peer_agent"])
    );
}

#[test]
fn llm_agent_executes_multiple_tool_calls_from_one_model_response_before_next_model_request() {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            tool_call_response(vec![
                ToolCall {
                    id: "call-1".to_string(),
                    name: "echo_a".to_string(),
                    args: json!({ "value": "a" }),
                },
                ToolCall {
                    id: "call-2".to_string(),
                    name: "echo_b".to_string(),
                    args: json!({ "value": "b" }),
                },
            ]),
            LlmResponse {
                content: Some(text_content(Role::Model, "done")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let tool_a = FunctionTool::new(
        "echo_a",
        "Echoes A.",
        |_ctx: &mut ToolContext, args: Value| Ok(json!({ "a": args["value"] })),
    );
    let tool_b = FunctionTool::new(
        "echo_b",
        "Echoes B.",
        |_ctx: &mut ToolContext, args: Value| Ok(json!({ "b": args["value"] })),
    );
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(tool_a), Box::new(tool_b)],
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: TransferPolicy::default(),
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

    let events = runner
        .run("user-1", "session-1", text_content(Role::User, "run both"))
        .unwrap();

    assert_eq!(events.len(), 5);
    assert_eq!(events[2].author, "echo_a");
    assert_eq!(events[3].author, "echo_b");
    assert_eq!(events[4].author, "assistant");
}

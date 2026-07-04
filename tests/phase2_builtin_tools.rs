use std::{sync::Arc, time::SystemTime};

use serde_json::json;

use r_agent::{
    Result,
    agent::{CustomAgent, InvocationContext},
    artifact::{Artifact, ArtifactService, InMemoryArtifactService},
    content::{Content, Part, Role, ToolCall},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    memory::{InMemoryMemoryService, MemoryService},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, Session},
    tool::{AgentTool, ExitLoopTool, LoadArtifactsTool, PreloadMemoryTool, Tool, ToolContext},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn model_tool_call(name: &str, args: serde_json::Value) -> LlmResponse {
    LlmResponse {
        content: Some(Content {
            role: Role::Model,
            parts: vec![Part::ToolCall(ToolCall {
                id: format!("call-{name}"),
                name: name.to_string(),
                args,
            })],
        }),
        partial: false,
        usage: None,
        metadata: None,
    }
}

fn text_event(id: &str, author: &str, text: &str) -> Event {
    Event {
        id: id.to_string(),
        invocation_id: "old-invocation".to_string(),
        branch: None,
        author: author.to_string(),
        timestamp: SystemTime::UNIX_EPOCH,
        content: Some(text_content(Role::Model, text)),
        actions: EventActions::default(),
        partial: false,
    }
}

fn tool_context() -> ToolContext {
    ToolContext {
        invocation_id: "invocation-1".to_string(),
        tool_call_id: Some("call-1".to_string()),
        session_snapshot: Session::new("demo_app", "user-1", "session-1"),
        actions: EventActions::default(),
        confirmation: None,
        artifacts: r_agent::artifact::ArtifactFacade::new_in_memory(
            "demo_app",
            "user-1",
            "session-1",
        ),
        memory: r_agent::memory::MemoryFacade::new_in_memory("demo_app", "user-1"),
    }
}

#[test]
fn preload_memory_tool_injects_memory_without_exposing_function_declaration() -> Result<()> {
    let memory_service: Arc<dyn MemoryService> = Arc::new(InMemoryMemoryService::new());
    let mut old_session = Session::new("demo_app", "user-1", "old-session");
    old_session.events.push(text_event(
        "memory-1",
        "user",
        "I prefer Rust for systems work.",
    ));
    memory_service.add_session_to_memory(old_session)?;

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
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "Use relevant memory.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(PreloadMemoryTool::new())],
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
    let runner = Runner::with_memory_service(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        memory_service,
    );

    runner.run(
        "user-1",
        "session-1",
        text_content(Role::User, "Rust preference?"),
    )?;

    let request = &model_handle.requests()[0];
    assert!(request.tools.is_empty());
    assert!(
        request
            .system_prompt
            .as_ref()
            .unwrap()
            .contains("<PAST_CONVERSATIONS>")
    );
    assert!(
        request
            .system_prompt
            .as_ref()
            .unwrap()
            .contains("I prefer Rust for systems work.")
    );

    Ok(())
}

#[test]
fn load_artifacts_tool_reads_latest_artifact() -> Result<()> {
    let artifact_service: Arc<dyn ArtifactService> = Arc::new(InMemoryArtifactService::new());
    let artifact_facade = r_agent::artifact::ArtifactFacade::new(
        "demo_app",
        "user-1",
        "session-1",
        Arc::clone(&artifact_service),
    );
    artifact_facade.save("report.md", Artifact::text("artifact body"))?;

    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            model_tool_call("load_artifacts", json!({ "names": ["report.md"] })),
            LlmResponse {
                content: Some(text_content(Role::Model, "loaded")),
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
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(LoadArtifactsTool::new())],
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
    let runner = Runner::with_artifact_service(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        artifact_service,
    );

    let events = runner.run("user-1", "session-1", text_content(Role::User, "load it"))?;
    let Part::ToolResponse(response) = &events[2].content.as_ref().unwrap().parts[0] else {
        panic!("expected tool response");
    };

    assert_eq!(response.name, "load_artifacts");
    assert_eq!(response.result["artifacts"][0]["name"], "report.md");
    assert_eq!(response.result["artifacts"][0]["text"], "artifact body");
    assert!(
        model_handle.requests()[0]
            .system_prompt
            .as_ref()
            .unwrap()
            .contains("report.md")
    );

    Ok(())
}

#[test]
fn exit_loop_tool_stops_llm_tool_loop() -> Result<()> {
    let model = FakeModel::new_sequence(
        "fake-model",
        vec![
            model_tool_call("exit_loop", json!({ "reason": "done" })),
            LlmResponse {
                content: Some(text_content(Role::Model, "should not be called")),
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
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(ExitLoopTool::new())],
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

    let events = runner.run("user-1", "session-1", text_content(Role::User, "stop"))?;

    assert_eq!(model_handle.requests().len(), 1);
    assert!(events[2].actions.skip_summarization);
    assert_eq!(events.len(), 3);

    Ok(())
}

#[test]
fn agent_tool_runs_wrapped_agent_and_returns_event_text() -> Result<()> {
    let child = CustomAgent::new(
        "researcher",
        "Researches a topic.",
        |_ctx: InvocationContext| {
            Ok(vec![Event {
                id: "event-1".to_string(),
                invocation_id: "invocation-1".to_string(),
                branch: None,
                author: "researcher".to_string(),
                timestamp: SystemTime::UNIX_EPOCH,
                content: Some(text_content(Role::Model, "child answer")),
                actions: EventActions::default(),
                partial: false,
            }])
        },
    );
    let tool = AgentTool::new(Arc::new(child));
    let mut ctx = tool_context();

    let result = tool.run(&mut ctx, json!({ "input": "question" }))?;

    assert_eq!(result["agent"], "researcher");
    assert_eq!(result["events"][0]["text"], "child answer");

    Ok(())
}

use std::sync::Arc;

use serde_json::json;

use r_agent::{
    Result,
    artifact::{
        Artifact, ArtifactFacade, ArtifactService, InMemoryArtifactService, ListArtifactsRequest,
        LoadArtifactRequest, SaveArtifactRequest,
    },
    content::{Content, Part, Role, ToolCall},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::InMemorySessionService,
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
            name: "write_report".to_string(),
            args: json!({ "text": "artifact body" }),
        })],
    }
}

#[test]
fn in_memory_artifact_service_saves_and_loads_versions() {
    let service = InMemoryArtifactService::new();

    let first = service
        .save(SaveArtifactRequest {
            app_name: "demo_app".to_string(),
            user_id: "user-1".to_string(),
            session_id: "session-1".to_string(),
            name: "report.md".to_string(),
            artifact: Artifact::text("v1"),
            version: None,
        })
        .unwrap();
    let second = service
        .save(SaveArtifactRequest {
            app_name: "demo_app".to_string(),
            user_id: "user-1".to_string(),
            session_id: "session-1".to_string(),
            name: "report.md".to_string(),
            artifact: Artifact::text("v2"),
            version: None,
        })
        .unwrap();

    assert_eq!(first.version, 1);
    assert_eq!(second.version, 2);

    let latest = service
        .load(LoadArtifactRequest {
            app_name: "demo_app".to_string(),
            user_id: "user-1".to_string(),
            session_id: "session-1".to_string(),
            name: "report.md".to_string(),
            version: None,
        })
        .unwrap();
    let first_version = service
        .load_version(
            LoadArtifactRequest {
                app_name: "demo_app".to_string(),
                user_id: "user-1".to_string(),
                session_id: "session-1".to_string(),
                name: "report.md".to_string(),
                version: None,
            },
            1,
        )
        .unwrap();
    let list = service
        .list(ListArtifactsRequest {
            app_name: "demo_app".to_string(),
            user_id: "user-1".to_string(),
            session_id: "session-1".to_string(),
        })
        .unwrap();

    assert_eq!(latest.version, 2);
    assert_eq!(latest.artifact, Artifact::text("v2"));
    assert_eq!(first_version.version, 1);
    assert_eq!(first_version.artifact, Artifact::text("v1"));
    assert_eq!(list.names, vec!["report.md"]);
}

#[test]
fn tool_context_save_artifact_records_event_delta() {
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
                content: Some(text_content(Role::Model, "saved")),
                partial: false,
                usage: None,
                metadata: None,
            },
        ],
    );
    let artifact_service: Arc<dyn ArtifactService> = Arc::new(InMemoryArtifactService::new());
    let artifact_facade = ArtifactFacade::new(
        "demo_app",
        "user-1",
        "session-1",
        Arc::clone(&artifact_service),
    );
    let tool = FunctionTool::new("write_report", "Writes a report artifact.", |ctx, args| {
        let body = args["text"].as_str().unwrap_or_default();
        let version = ctx.save_artifact("report.md", Artifact::text(body))?;
        Ok(json!({ "version": version }))
    });
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A helpful assistant.".to_string(),
        global_instruction: None,
        system_prompt: "You are helpful.".to_string(),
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
    });
    let runner = Runner::with_artifact_service(
        "demo_app",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
        artifact_service,
    );

    let events = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "write report"),
        )
        .unwrap();

    assert_eq!(events[2].actions.artifact_delta.get("report.md"), Some(&1));
    assert_eq!(
        artifact_facade.load("report.md").unwrap().artifact,
        Artifact::text("artifact body")
    );
}

#[test]
fn artifact_supports_binary_inline_data_shape() -> Result<()> {
    let artifact = Artifact::bytes("application/octet-stream", vec![1, 2, 3]);

    assert_eq!(artifact.mime_type, "application/octet-stream");
    assert_eq!(artifact.data, vec![1, 2, 3]);

    Ok(())
}

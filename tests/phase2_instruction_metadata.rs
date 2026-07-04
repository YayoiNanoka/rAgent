use std::sync::Arc;

use r_agent::{
    agent::{Agent, InvocationContext},
    artifact::ArtifactFacade,
    content::{Content, Part, Role},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    memory::MemoryFacade,
    model::{FakeModel, LlmResponse, LlmResponseMetadata, ModelError},
    plugin::PluginManager,
    session::Session,
    telemetry::NoopTelemetry,
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn test_context(session_snapshot: Session) -> InvocationContext {
    InvocationContext {
        app_name: "demo_app".to_string(),
        user_id: "user-1".to_string(),
        session_id: "session-1".to_string(),
        invocation_id: "invocation-1".to_string(),
        session_snapshot,
        agent_name: "assistant".to_string(),
        parent_agent_name: None,
        peer_agent_names: Vec::new(),
        user_input: text_content(Role::User, "hello"),
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
        plugin_manager: PluginManager::default(),
        telemetry: Arc::new(NoopTelemetry::new()),
    }
}

#[test]
fn global_instruction_and_instruction_provider_are_added_to_system_prompt() {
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
        global_instruction: Some("Global policy for {tenant}.".to_string()),
        system_prompt: "Local prompt for {tenant}.".to_string(),
        instruction_provider: Some(Arc::new(|ctx, session| {
            Ok(Some(format!(
                "Dynamic instruction for {} with {} events.",
                ctx.user_id,
                session.events.len()
            )))
        })),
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
        output_schema: None,
        output_key: None,
    });

    let mut session = Session::new("demo_app", "user-1", "session-1");
    session.state.insert("tenant".to_string(), "acme".into());

    agent.run(test_context(session)).unwrap();

    assert_eq!(
        model_handle.requests()[0].system_prompt,
        Some(
            "Global policy for acme.\n\nLocal prompt for acme.\n\nDynamic instruction for user-1 with 0 events."
                .to_string()
        )
    );
}

#[test]
fn llm_response_metadata_can_carry_finish_reason_error_and_model_version() {
    let metadata = LlmResponseMetadata {
        finish_reason: Some("stop".to_string()),
        model_version: Some("fake-2026-07".to_string()),
        error: Some(ModelError {
            code: "rate_limit".to_string(),
            message: "try later".to_string(),
            details: None,
        }),
        citations: Vec::new(),
        grounding_metadata: None,
    };

    let response = LlmResponse {
        content: None,
        partial: false,
        usage: None,
        metadata: Some(metadata.clone()),
    };

    assert_eq!(response.metadata, Some(metadata));
}

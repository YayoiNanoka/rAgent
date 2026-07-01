use r_agent::{
    content::{Content, Part, Role},
    model::{LlmRequest, Model, ModelConfig, OpenAiCompatibleModel},
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

#[test]
fn real_openai_compatible_text_generation_when_enabled() {
    if std::env::var("RUN_REAL_MODEL_TESTS").ok().as_deref() != Some("1") {
        return;
    }

    let api_key_env = std::env::var("R_AGENT_OPENAI_API_KEY_ENV")
        .unwrap_or_else(|_| "OPENAI_API_KEY".to_string());
    if std::env::var(&api_key_env).is_err() {
        return;
    }

    let model = OpenAiCompatibleModel::new(ModelConfig {
        provider: std::env::var("R_AGENT_OPENAI_PROVIDER").unwrap_or_else(|_| "openai".to_string()),
        protocol: "openai-compatible".to_string(),
        model: std::env::var("R_AGENT_OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string()),
        base_url: Some(
            std::env::var("R_AGENT_OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),
        ),
        api_key_env: Some(api_key_env),
    });

    let response = model
        .generate(LlmRequest {
            model: model.name().to_string(),
            system_prompt: Some("Reply with exactly: pong".to_string()),
            contents: vec![text_content(Role::User, "ping")],
            tools: Vec::new(),
            generate_content_config: None,
            output_schema: None,
        })
        .unwrap();

    assert!(response.content.is_some());
}

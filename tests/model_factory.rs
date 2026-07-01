use r_agent::model::{DefaultModelFactory, ModelConfig, ModelFactory};

#[test]
fn default_model_factory_creates_openai_compatible_model() {
    let model = DefaultModelFactory::new()
        .create(ModelConfig {
            provider: "deepseek".to_string(),
            protocol: "openai-compatible".to_string(),
            model: "deepseek-chat".to_string(),
            base_url: Some("https://api.deepseek.com/v1".to_string()),
            api_key_env: Some("DEEPSEEK_API_KEY".to_string()),
        })
        .unwrap();

    assert_eq!(model.name(), "deepseek-chat");
}

#[test]
fn default_model_factory_rejects_unknown_protocol() {
    let result = DefaultModelFactory::new().create(ModelConfig {
            provider: "example".to_string(),
            protocol: "unknown-protocol".to_string(),
            model: "example-model".to_string(),
            base_url: None,
            api_key_env: None,
        });
    let err = match result {
        Ok(_) => panic!("expected unsupported protocol error"),
        Err(err) => err,
    };

    assert_eq!(err.to_string(), "unsupported model protocol: unknown-protocol");
}

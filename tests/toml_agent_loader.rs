use std::{
    fs,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use r_agent::{
    agent::{AgentLoader, TomlAgentLoader},
    model::DefaultModelFactory,
    tool::{FunctionTool, ToolContext, ToolRegistry},
};

fn write_config(contents: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "r_agent_config_{}.toml",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::write(&path, contents).unwrap();
    path
}

fn registry() -> ToolRegistry {
    let mut registry = ToolRegistry::new();
    registry
        .register(Arc::new(FunctionTool::new(
            "get_weather",
            "Gets weather.",
            |_ctx: &mut ToolContext, _args: Value| Ok(json!({ "forecast": "sunny" })),
        )))
        .unwrap();
    registry
}

#[test]
fn toml_agent_loader_loads_llm_agent_tree() {
    let path = write_config(
        r#"
root_agent = "assistant"

[models.fake_openai]
provider = "test"
protocol = "openai-compatible"
model = "test-model"
base_url = "http://localhost:11434/v1"
api_key_env = "TEST_API_KEY"

[agents.assistant]
type = "llm"
description = "Main assistant."
model = "fake_openai"
system_prompt = "You are helpful."
include_contents = "default"
max_steps = 4
tools = ["get_weather"]
sub_agents = ["researcher"]

[agents.assistant.generate_content_config]
temperature = 0.2
top_p = 0.9
max_output_tokens = 128
stop_sequences = ["END"]

[agents.researcher]
type = "llm"
description = "Research assistant."
model = "fake_openai"
system_prompt = "Research carefully."
include_contents = "none"
max_steps = 2
tools = []
sub_agents = []
"#,
    );

    let loader =
        TomlAgentLoader::from_path(&path, Arc::new(DefaultModelFactory::new()), registry())
            .unwrap();

    assert_eq!(
        loader.list_agents().unwrap(),
        vec!["assistant".to_string(), "researcher".to_string()]
    );
    let root = loader.root_agent().unwrap();
    assert_eq!(root.name(), "assistant");
    assert_eq!(root.sub_agents()[0].name(), "researcher");
}

#[test]
fn toml_agent_loader_rejects_unknown_tool() {
    let path = write_config(
        r#"
root_agent = "assistant"

[models.fake_openai]
provider = "test"
protocol = "openai-compatible"
model = "test-model"
base_url = "http://localhost:11434/v1"

[agents.assistant]
type = "llm"
description = "Main assistant."
model = "fake_openai"
system_prompt = "You are helpful."
include_contents = "default"
max_steps = 4
tools = ["missing_tool"]
sub_agents = []
"#,
    );

    let err = match TomlAgentLoader::from_path(
        &path,
        Arc::new(DefaultModelFactory::new()),
        ToolRegistry::new(),
    ) {
        Ok(_) => panic!("expected unknown tool error"),
        Err(err) => err,
    };

    assert_eq!(err.to_string(), "unknown tool in config: missing_tool");
}

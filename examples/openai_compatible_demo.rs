use serde_json::{Value, json};

use r_agent::{
    Result,
    content::{Content, Part, Role},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{ModelConfig, OpenAiCompatibleModel},
    runner::Runner,
    session::InMemorySessionService,
    tool::{Tool, ToolContext},
};

struct GetTimeTool;

impl Tool for GetTimeTool {
    fn name(&self) -> &str {
        "get_time"
    }

    fn description(&self) -> &str {
        "Returns the current Unix timestamp in seconds."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, _ctx: &mut ToolContext, _args: Value) -> Result<Value> {
        let seconds = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|err| r_agent::Error::msg(format!("system time error: {err}")))?
            .as_secs();
        Ok(json!({ "unix_seconds": seconds }))
    }
}

fn main() -> Result<()> {
    let prompt = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let prompt = if prompt.is_empty() {
        "Use get_time and tell me the current Unix timestamp.".to_string()
    } else {
        prompt
    };
    let api_key_env = std::env::var("R_AGENT_OPENAI_API_KEY_ENV")
        .unwrap_or_else(|_| "OPENAI_API_KEY".to_string());
    let model_name =
        std::env::var("R_AGENT_OPENAI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());
    let model = OpenAiCompatibleModel::new(ModelConfig {
        provider: std::env::var("R_AGENT_OPENAI_PROVIDER").unwrap_or_else(|_| "openai".to_string()),
        protocol: "openai-compatible".to_string(),
        model: model_name,
        base_url: Some(
            std::env::var("R_AGENT_OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".to_string()),
        ),
        api_key_env: Some(api_key_env),
    });
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "A tool-using assistant.".to_string(),
        global_instruction: None,
        system_prompt: "Use tools when useful, then answer the user.".to_string(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: vec![Box::new(GetTimeTool)],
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
        "openai_compatible_demo",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );
    let events = runner.run(
        "demo_user",
        "demo_session",
        Content {
            role: Role::User,
            parts: vec![Part::Text(prompt)],
        },
    )?;

    for event in events {
        println!("{:?}", event);
    }

    Ok(())
}

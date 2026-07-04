use std::{collections::HashMap, fs, path::Path, sync::Arc};

use serde::Deserialize;

use crate::{
    Error, Result,
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{DefaultModelFactory, GenerateContentConfig, ModelConfig, ModelFactory},
    tool::{StaticToolset, ToolRegistry, ToolsetRegistry},
};

use super::{Agent, AgentLoader, MultiAgentLoader};

pub struct TomlAgentLoader {
    inner: MultiAgentLoader,
}

impl TomlAgentLoader {
    pub fn from_path(
        path: impl AsRef<Path>,
        model_factory: Arc<dyn ModelFactory>,
        tool_registry: ToolRegistry,
    ) -> Result<Self> {
        let source = fs::read_to_string(path)
            .map_err(|err| Error::msg(format!("failed to read agent config: {err}")))?;
        Self::from_str(
            &source,
            model_factory,
            tool_registry,
            ToolsetRegistry::new(),
        )
    }

    pub fn from_str(
        source: &str,
        model_factory: Arc<dyn ModelFactory>,
        tool_registry: ToolRegistry,
        toolset_registry: ToolsetRegistry,
    ) -> Result<Self> {
        let config = toml::from_str::<AdkTomlConfig>(source)
            .map_err(|err| Error::msg(format!("invalid agent config TOML: {err}")))?;
        let mut builder = TomlAgentBuilder {
            config,
            model_factory,
            tool_registry,
            toolset_registry,
            built_agents: HashMap::new(),
        };

        let root = builder.build_agent(&builder.config.root_agent.clone())?;
        let agents = builder.built_agents.values().cloned().collect::<Vec<_>>();
        Ok(Self {
            inner: MultiAgentLoader::new(root, agents)?,
        })
    }

    pub fn from_path_with_defaults(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_path(
            path,
            Arc::new(DefaultModelFactory::new()),
            ToolRegistry::new(),
        )
    }
}

impl AgentLoader for TomlAgentLoader {
    fn list_agents(&self) -> Result<Vec<String>> {
        self.inner.list_agents()
    }

    fn load_agent(&self, name: &str) -> Result<Arc<dyn Agent>> {
        self.inner.load_agent(name)
    }

    fn root_agent(&self) -> Result<Arc<dyn Agent>> {
        self.inner.root_agent()
    }
}

struct TomlAgentBuilder {
    config: AdkTomlConfig,
    model_factory: Arc<dyn ModelFactory>,
    tool_registry: ToolRegistry,
    toolset_registry: ToolsetRegistry,
    built_agents: HashMap<String, Arc<dyn Agent>>,
}

impl TomlAgentBuilder {
    fn build_agent(&mut self, id: &str) -> Result<Arc<dyn Agent>> {
        if let Some(agent) = self.built_agents.get(id) {
            return Ok(agent.clone());
        }

        let config = self
            .config
            .agents
            .get(id)
            .cloned()
            .ok_or_else(|| Error::msg(format!("agent config not found: {id}")))?;

        if config.agent_type != "llm" {
            return Err(Error::msg(format!(
                "unsupported agent type for {id}: {}",
                config.agent_type
            )));
        }

        let model_config = self
            .config
            .models
            .get(&config.model)
            .cloned()
            .ok_or_else(|| Error::msg(format!("model config not found: {}", config.model)))?;
        let model = self.model_factory.create(model_config.into())?;
        let sub_agents = config
            .sub_agents
            .iter()
            .map(|name| self.build_agent(name))
            .collect::<Result<Vec<_>>>()?;
        let static_tools = config
            .tools
            .iter()
            .map(|name| self.tool_registry.get(name))
            .collect::<Result<Vec<_>>>()?;
        let mut toolsets = config
            .toolsets
            .iter()
            .map(|name| self.toolset_registry.get(name))
            .collect::<Result<Vec<_>>>()?;
        if !static_tools.is_empty() {
            toolsets.push(Arc::new(StaticToolset::new(
                format!("{id}_static_tools"),
                static_tools,
            )));
        }

        let agent = Arc::new(LlmAgent::new(LlmAgentConfig {
            name: config.name.unwrap_or_else(|| id.to_string()),
            description: config.description,
            global_instruction: None,
            system_prompt: config.system_prompt.unwrap_or_default(),
            instruction_provider: None,
            model,
            generate_content_config: config.generate_content_config.map(Into::into),
            tools: Vec::new(),
            toolsets,
            sub_agents,
            transfer_policy: Default::default(),
            max_steps: config.max_steps.unwrap_or(8),
            include_contents: parse_include_contents(config.include_contents.as_deref())?,
            callbacks: LlmAgentCallbacks::default(),
            input_schema: None,
            output_schema: None,
            output_key: None,
        }));
        self.built_agents.insert(id.to_string(), agent.clone());
        Ok(agent)
    }
}

fn parse_include_contents(value: Option<&str>) -> Result<IncludeContents> {
    match value.unwrap_or("default") {
        "default" => Ok(IncludeContents::Default),
        "none" => Ok(IncludeContents::None),
        other => Err(Error::msg(format!("unsupported include_contents: {other}"))),
    }
}

#[derive(Debug, Clone, Deserialize)]
struct AdkTomlConfig {
    root_agent: String,
    models: HashMap<String, TomlModelConfig>,
    agents: HashMap<String, TomlAgentConfig>,
}

#[derive(Debug, Clone, Deserialize)]
struct TomlModelConfig {
    provider: String,
    protocol: String,
    model: String,
    base_url: Option<String>,
    api_key_env: Option<String>,
}

impl From<TomlModelConfig> for ModelConfig {
    fn from(config: TomlModelConfig) -> Self {
        Self {
            provider: config.provider,
            protocol: config.protocol,
            model: config.model,
            base_url: config.base_url,
            api_key_env: config.api_key_env,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct TomlAgentConfig {
    #[serde(rename = "type")]
    agent_type: String,
    name: Option<String>,
    description: String,
    model: String,
    system_prompt: Option<String>,
    include_contents: Option<String>,
    max_steps: Option<usize>,
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    toolsets: Vec<String>,
    #[serde(default)]
    sub_agents: Vec<String>,
    generate_content_config: Option<TomlGenerateContentConfig>,
}

#[derive(Debug, Clone, Deserialize)]
struct TomlGenerateContentConfig {
    temperature: Option<f64>,
    top_p: Option<f64>,
    max_output_tokens: Option<u32>,
    #[serde(default)]
    stop_sequences: Vec<String>,
}

impl From<TomlGenerateContentConfig> for GenerateContentConfig {
    fn from(config: TomlGenerateContentConfig) -> Self {
        Self {
            temperature: config.temperature,
            top_p: config.top_p,
            max_output_tokens: config.max_output_tokens,
            stop_sequences: config.stop_sequences,
        }
    }
}

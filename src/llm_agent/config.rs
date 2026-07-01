use std::sync::Arc;

use serde_json::Value;

use crate::{
    agent::Agent,
    model::{GenerateContentConfig, Model},
    tool::{Tool, Toolset},
};

use super::{IncludeContents, LlmAgentCallbacks};

pub struct LlmAgentConfig {
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: Box<dyn Model>,
    pub generate_content_config: Option<GenerateContentConfig>,
    pub tools: Vec<Box<dyn Tool>>,
    pub toolsets: Vec<Arc<dyn Toolset>>,
    pub sub_agents: Vec<Arc<dyn Agent>>,
    pub max_steps: usize,
    pub include_contents: IncludeContents,
    pub callbacks: LlmAgentCallbacks,
    pub input_schema: Option<Value>,
    pub output_schema: Option<Value>,
    pub output_key: Option<String>,
}

use std::sync::Arc;

use serde_json::Value;

use crate::{
    Result,
    agent::{Agent, InvocationContext},
    model::{GenerateContentConfig, Model},
    session::Session,
    tool::{Tool, Toolset},
};

use super::{IncludeContents, LlmAgentCallbacks};

pub type InstructionProvider =
    Arc<dyn Fn(&InvocationContext, &Session) -> Result<Option<String>> + Send + Sync>;

pub struct LlmAgentConfig {
    pub name: String,
    pub description: String,
    pub global_instruction: Option<String>,
    pub system_prompt: String,
    pub instruction_provider: Option<InstructionProvider>,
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

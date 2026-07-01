use std::sync::Arc;

use crate::{agent::Agent, model::Model, tool::Tool};

use super::{IncludeContents, LlmAgentCallbacks};

pub struct LlmAgentConfig {
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: Box<dyn Model>,
    pub tools: Vec<Box<dyn Tool>>,
    pub sub_agents: Vec<Arc<dyn Agent>>,
    pub max_steps: usize,
    pub include_contents: IncludeContents,
    pub callbacks: LlmAgentCallbacks,
}

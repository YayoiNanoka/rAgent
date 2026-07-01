use std::sync::Arc;

use crate::{Result, event::Event};

use super::{Agent, IntoAgentArc, InvocationContext};

pub struct CustomAgent {
    name: String,
    description: String,
    handler: Box<dyn Fn(InvocationContext) -> Result<Vec<Event>> + Send + Sync>,
    sub_agents: Vec<Arc<dyn Agent>>,
}

impl CustomAgent {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        handler: impl Fn(InvocationContext) -> Result<Vec<Event>> + Send + Sync + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            handler: Box::new(handler),
            sub_agents: Vec::new(),
        }
    }

    pub fn with_sub_agent(mut self, sub_agent: impl IntoAgentArc) -> Self {
        self.sub_agents.push(sub_agent.into_agent_arc());
        self
    }

    pub fn with_sub_agents(mut self, sub_agents: Vec<Arc<dyn Agent>>) -> Self {
        self.sub_agents = sub_agents;
        self
    }
}

impl Agent for CustomAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn sub_agents(&self) -> &[Arc<dyn Agent>] {
        &self.sub_agents
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>> {
        (self.handler)(ctx)
    }
}

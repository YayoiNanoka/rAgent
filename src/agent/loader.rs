use std::{collections::HashMap, sync::Arc};

use crate::{Error, Result};

use super::{Agent, validate_agent_names};

pub trait AgentLoader: Send + Sync {
    fn list_agents(&self) -> Result<Vec<String>>;

    fn load_agent(&self, name: &str) -> Result<Arc<dyn Agent>>;

    fn root_agent(&self) -> Result<Arc<dyn Agent>>;
}

pub struct SingleAgentLoader {
    root_agent: Arc<dyn Agent>,
}

impl SingleAgentLoader {
    pub fn new(root_agent: Arc<dyn Agent>) -> Self {
        Self { root_agent }
    }
}

impl AgentLoader for SingleAgentLoader {
    fn list_agents(&self) -> Result<Vec<String>> {
        Ok(vec![self.root_agent.name().to_string()])
    }

    fn load_agent(&self, name: &str) -> Result<Arc<dyn Agent>> {
        if self.root_agent.name() == name {
            Ok(self.root_agent.clone())
        } else {
            Err(Error::msg(format!("agent not found: {name}")))
        }
    }

    fn root_agent(&self) -> Result<Arc<dyn Agent>> {
        Ok(self.root_agent.clone())
    }
}

pub struct MultiAgentLoader {
    root_agent: Arc<dyn Agent>,
    agents: HashMap<String, Arc<dyn Agent>>,
}

impl MultiAgentLoader {
    pub fn new(root_agent: Arc<dyn Agent>, agents: Vec<Arc<dyn Agent>>) -> Result<Self> {
        validate_agent_names(root_agent.as_ref())?;

        let mut by_name = HashMap::new();
        for agent in agents {
            let name = agent.name().to_string();
            if by_name.insert(name.clone(), agent).is_some() {
                return Err(Error::msg(format!("duplicate agent name: {name}")));
            }
        }

        if !by_name.contains_key(root_agent.name()) {
            by_name.insert(root_agent.name().to_string(), root_agent.clone());
        }

        Ok(Self {
            root_agent,
            agents: by_name,
        })
    }
}

impl AgentLoader for MultiAgentLoader {
    fn list_agents(&self) -> Result<Vec<String>> {
        let mut names = self.agents.keys().cloned().collect::<Vec<_>>();
        names.sort();
        Ok(names)
    }

    fn load_agent(&self, name: &str) -> Result<Arc<dyn Agent>> {
        self.agents
            .get(name)
            .cloned()
            .ok_or_else(|| Error::msg(format!("agent not found: {name}")))
    }

    fn root_agent(&self) -> Result<Arc<dyn Agent>> {
        Ok(self.root_agent.clone())
    }
}

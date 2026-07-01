use std::{collections::HashMap, sync::Arc};

use crate::{Error, Result};

use super::{Tool, Toolset};

#[derive(Default, Clone)]
pub struct ToolRegistry {
    tools: HashMap<String, Arc<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, tool: Arc<dyn Tool>) -> Result<()> {
        let name = tool.name().to_string();
        if self.tools.insert(name.clone(), tool).is_some() {
            return Err(Error::msg(format!("duplicate tool name: {name}")));
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<Arc<dyn Tool>> {
        self.tools
            .get(name)
            .cloned()
            .ok_or_else(|| Error::msg(format!("unknown tool in config: {name}")))
    }
}

#[derive(Default, Clone)]
pub struct ToolsetRegistry {
    toolsets: HashMap<String, Arc<dyn Toolset>>,
}

impl ToolsetRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, toolset: Arc<dyn Toolset>) -> Result<()> {
        let name = toolset.name().to_string();
        if self.toolsets.insert(name.clone(), toolset).is_some() {
            return Err(Error::msg(format!("duplicate toolset name: {name}")));
        }
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<Arc<dyn Toolset>> {
        self.toolsets
            .get(name)
            .cloned()
            .ok_or_else(|| Error::msg(format!("unknown toolset in config: {name}")))
    }
}

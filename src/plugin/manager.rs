use std::{fmt, sync::Arc};

use serde_json::Value;

use crate::{
    Error, Result,
    agent::InvocationContext,
    content::{Content, ToolCall},
    event::Event,
    model::{LlmRequest, LlmResponse},
    tool::ToolContext,
};

use super::Plugin;

#[derive(Clone, Default)]
pub struct PluginManager {
    plugins: Arc<Vec<Arc<dyn Plugin>>>,
}

impl PluginManager {
    pub fn new(plugins: Vec<Arc<dyn Plugin>>) -> Result<Self> {
        let mut names = Vec::with_capacity(plugins.len());
        for plugin in &plugins {
            let name = plugin.name();
            if names.contains(&name) {
                return Err(Error::msg(format!("plugin already registered: {name}")));
            }
            names.push(name);
        }

        Ok(Self {
            plugins: Arc::new(plugins),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub fn run_on_user_message(
        &self,
        ctx: &InvocationContext,
        content: &mut Content,
    ) -> Result<()> {
        for plugin in self.plugins.iter() {
            plugin.on_user_message(ctx, content)?;
        }
        Ok(())
    }

    pub fn run_before_run(&self, ctx: &InvocationContext) -> Result<Option<Content>> {
        for plugin in self.plugins.iter() {
            if let Some(content) = plugin.before_run(ctx)? {
                return Ok(Some(content));
            }
        }
        Ok(None)
    }

    pub fn run_after_run(&self, ctx: &InvocationContext, events: &[Event]) -> Result<()> {
        for plugin in self.plugins.iter() {
            plugin.after_run(ctx, events)?;
        }
        Ok(())
    }

    pub fn run_on_event(&self, ctx: &InvocationContext, event: &mut Event) -> Result<()> {
        for plugin in self.plugins.iter() {
            plugin.on_event(ctx, event)?;
        }
        Ok(())
    }

    pub fn run_before_agent(&self, ctx: &InvocationContext) -> Result<Option<Content>> {
        for plugin in self.plugins.iter() {
            if let Some(content) = plugin.before_agent(ctx)? {
                return Ok(Some(content));
            }
        }
        Ok(None)
    }

    pub fn run_after_agent(
        &self,
        ctx: &InvocationContext,
        events: &[Event],
    ) -> Result<Option<Content>> {
        for plugin in self.plugins.iter() {
            if let Some(content) = plugin.after_agent(ctx, events)? {
                return Ok(Some(content));
            }
        }
        Ok(None)
    }

    pub fn run_before_model(
        &self,
        ctx: &InvocationContext,
        request: &mut LlmRequest,
    ) -> Result<Option<LlmResponse>> {
        for plugin in self.plugins.iter() {
            if let Some(response) = plugin.before_model(ctx, request)? {
                return Ok(Some(response));
            }
        }
        Ok(None)
    }

    pub fn run_after_model(
        &self,
        ctx: &InvocationContext,
        request: &LlmRequest,
        response: &mut LlmResponse,
    ) -> Result<Option<LlmResponse>> {
        for plugin in self.plugins.iter() {
            if let Some(replacement) = plugin.after_model(ctx, request, response)? {
                return Ok(Some(replacement));
            }
        }
        Ok(None)
    }

    pub fn run_on_model_error(
        &self,
        ctx: &InvocationContext,
        request: &LlmRequest,
        error: &Error,
    ) -> Result<Option<LlmResponse>> {
        for plugin in self.plugins.iter() {
            if let Some(response) = plugin.on_model_error(ctx, request, error)? {
                return Ok(Some(response));
            }
        }
        Ok(None)
    }

    pub fn run_before_tool(
        &self,
        ctx: &mut ToolContext,
        tool_call: &ToolCall,
    ) -> Result<Option<Value>> {
        for plugin in self.plugins.iter() {
            if let Some(result) = plugin.before_tool(ctx, tool_call)? {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }

    pub fn run_after_tool(
        &self,
        ctx: &mut ToolContext,
        tool_call: &ToolCall,
        result: &mut Value,
    ) -> Result<Option<Value>> {
        for plugin in self.plugins.iter() {
            if let Some(replacement) = plugin.after_tool(ctx, tool_call, result)? {
                return Ok(Some(replacement));
            }
        }
        Ok(None)
    }

    pub fn run_on_tool_error(
        &self,
        ctx: &mut ToolContext,
        tool_call: &ToolCall,
        error: &Error,
    ) -> Result<Option<Value>> {
        for plugin in self.plugins.iter() {
            if let Some(result) = plugin.on_tool_error(ctx, tool_call, error)? {
                return Ok(Some(result));
            }
        }
        Ok(None)
    }
}

impl fmt::Debug for PluginManager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PluginManager")
            .field("plugins_len", &self.plugins.len())
            .finish()
    }
}

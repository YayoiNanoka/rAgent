use std::{sync::Arc, time::UNIX_EPOCH};

use serde_json::{Value, json};

use crate::{
    Error, Result,
    agent::{Agent, InvocationContext},
    content::{Content, Part, Role},
    event::Event,
    plugin::PluginManager,
    telemetry::NoopTelemetry,
};

use super::{Tool, ToolContext};

pub struct AgentTool {
    agent: Arc<dyn Agent>,
    name: String,
    description: String,
}

impl AgentTool {
    pub fn new(agent: Arc<dyn Agent>) -> Self {
        let name = format!("agent_{}", agent.name());
        let description = format!("Runs the {} agent. {}", agent.name(), agent.description());
        Self {
            agent,
            name,
            description,
        }
    }
}

impl Tool for AgentTool {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        let input = args
            .get("input")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::msg("missing required parameter: input"))?;
        let user_input = Content {
            role: Role::User,
            parts: vec![Part::Text(input.to_string())],
        };
        let invocation = InvocationContext {
            app_name: ctx.session_snapshot.app_name.clone(),
            user_id: ctx.session_snapshot.user_id.clone(),
            session_id: ctx.session_snapshot.id.clone(),
            invocation_id: ctx.invocation_id.clone(),
            session_snapshot: ctx.session_snapshot.clone(),
            agent_name: self.agent.name().to_string(),
            parent_agent_name: None,
            peer_agent_names: Vec::new(),
            user_input,
            artifacts: ctx.artifacts.clone(),
            memory: ctx.memory.clone(),
            plugin_manager: PluginManager::default(),
            telemetry: Arc::new(NoopTelemetry::new()),
        };
        let events = self.agent.run(invocation)?;

        Ok(json!({
            "agent": self.agent.name(),
            "events": events.into_iter().map(event_json).collect::<Vec<_>>(),
        }))
    }
}

fn event_json(event: Event) -> Value {
    json!({
        "id": event.id,
        "author": event.author,
        "timestamp": event.timestamp.duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or_default(),
        "text": event.content
            .as_ref()
            .map(text_from_content)
            .unwrap_or_default(),
    })
}

fn text_from_content(content: &Content) -> String {
    content
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub const MODULE: &str = "llm_agent";

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use crate::{
    Result,
    agent::{Agent, InvocationContext},
    event::{Event, EventActions},
    model::{LlmRequest, Model},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct LlmAgentConfig {
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: Box<dyn Model>,
}

pub struct LlmAgent {
    name: String,
    description: String,
    system_prompt: String,
    model: Box<dyn Model>,
}

impl LlmAgent {
    pub fn new(config: LlmAgentConfig) -> Self {
        Self {
            name: config.name,
            description: config.description,
            system_prompt: config.system_prompt,
            model: config.model,
        }
    }

    fn build_request(&self, ctx: &InvocationContext) -> LlmRequest {
        let contents = ctx
            .session_snapshot
            .events
            .iter()
            .filter_map(|event| event.content.clone())
            .collect();

        LlmRequest {
            model: self.model.name().to_string(),
            system_prompt: if self.system_prompt.is_empty() {
                None
            } else {
                Some(self.system_prompt.clone())
            },
            contents,
        }
    }
}

impl Agent for LlmAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>> {
        let request = self.build_request(&ctx);
        let response = self.model.generate(request)?;
        let event = Event {
            id: next_id("llm-event"),
            invocation_id: ctx.invocation_id,
            author: self.name.clone(),
            timestamp: SystemTime::now(),
            content: response.content,
            actions: EventActions::default(),
            partial: response.partial,
        };

        Ok(vec![event])
    }
}

fn next_id(prefix: &str) -> String {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{id}")
}

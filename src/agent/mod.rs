pub const MODULE: &str = "agent";

use crate::{Result, content::Content, event::Event, session::Session};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationContext {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub invocation_id: String,
    pub session_snapshot: Session,
    pub agent_name: String,
    pub user_input: Content,
}

pub trait Agent {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>>;
}

pub struct CustomAgent {
    name: String,
    description: String,
    handler: Box<dyn Fn(InvocationContext) -> Result<Vec<Event>>>,
}

impl CustomAgent {
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        handler: impl Fn(InvocationContext) -> Result<Vec<Event>> + 'static,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            handler: Box::new(handler),
        }
    }
}

impl Agent for CustomAgent {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>> {
        (self.handler)(ctx)
    }
}

use crate::{Result, event::Event};

use super::{Agent, InvocationContext};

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

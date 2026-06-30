use crate::{Result, event::Event};

use super::{EventStream, InvocationContext, event_stream_from_result};

pub trait Agent: Send + Sync {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn sub_agents(&self) -> &[Box<dyn Agent>] {
        &[]
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>>;

    fn run_stream(&self, ctx: InvocationContext) -> EventStream<'_> {
        event_stream_from_result(self.run(ctx))
    }
}

pub fn find_agent<'a>(agent: &'a dyn Agent, name: &str) -> Option<&'a dyn Agent> {
    if agent.name() == name {
        return Some(agent);
    }

    for sub_agent in agent.sub_agents() {
        if let Some(found) = find_agent(sub_agent.as_ref(), name) {
            return Some(found);
        }
    }

    None
}

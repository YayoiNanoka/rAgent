use std::{collections::HashSet, sync::Arc};

use crate::{Result, event::Event};

use super::{AsyncEventStream, EventStream, InvocationContext, event_stream_from_result};

pub trait Agent: Send + Sync {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn sub_agents(&self) -> &[Arc<dyn Agent>] {
        &[]
    }

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>>;

    fn run_stream(&self, ctx: InvocationContext) -> EventStream<'_> {
        event_stream_from_result(self.run(ctx))
    }

    fn run_async_stream(&self, ctx: InvocationContext) -> AsyncEventStream<'_> {
        let events = self.run_stream(ctx).collect::<Vec<_>>();
        Box::pin(futures_util::stream::iter(events))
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

pub trait IntoAgentArc {
    fn into_agent_arc(self) -> Arc<dyn Agent>;
}

impl IntoAgentArc for Arc<dyn Agent> {
    fn into_agent_arc(self) -> Arc<dyn Agent> {
        self
    }
}

impl<T> IntoAgentArc for Arc<T>
where
    T: Agent + 'static,
{
    fn into_agent_arc(self) -> Arc<dyn Agent> {
        self
    }
}

impl IntoAgentArc for Box<dyn Agent> {
    fn into_agent_arc(self) -> Arc<dyn Agent> {
        Arc::from(self)
    }
}

impl<T> IntoAgentArc for Box<T>
where
    T: Agent + 'static,
{
    fn into_agent_arc(self) -> Arc<dyn Agent> {
        Arc::new(*self)
    }
}

pub fn validate_agent_names(agent: &dyn Agent) -> Result<()> {
    let mut seen = HashSet::new();
    validate_agent_names_inner(agent, &mut seen)
}

fn validate_agent_names_inner(agent: &dyn Agent, seen: &mut HashSet<String>) -> Result<()> {
    let name = agent.name().to_string();
    if !seen.insert(name.clone()) {
        return Err(crate::Error::msg(format!("duplicate agent name: {name}")));
    }

    for sub_agent in agent.sub_agents() {
        validate_agent_names_inner(sub_agent.as_ref(), seen)?;
    }

    Ok(())
}

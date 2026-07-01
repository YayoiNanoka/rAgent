use std::sync::Arc;

use crate::{
    Result,
    agent::{Agent, IntoAgentArc, InvocationContext},
    event::Event,
    session::Session,
};

pub struct SequentialAgent {
    name: String,
    description: String,
    sub_agents: Vec<Arc<dyn Agent>>,
}

impl SequentialAgent {
    pub fn new<T>(
        name: impl Into<String>,
        description: impl Into<String>,
        sub_agents: Vec<T>,
    ) -> Self
    where
        T: IntoAgentArc,
    {
        Self {
            name: name.into(),
            description: description.into(),
            sub_agents: sub_agents
                .into_iter()
                .map(IntoAgentArc::into_agent_arc)
                .collect(),
        }
    }
}

impl Agent for SequentialAgent {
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
        run_sub_agents_once(&self.sub_agents, ctx)
    }
}

pub(crate) fn run_sub_agents_once(
    sub_agents: &[Arc<dyn Agent>],
    ctx: InvocationContext,
) -> Result<Vec<Event>> {
    let mut session_snapshot = ctx.session_snapshot.clone();
    let mut events = Vec::new();

    for sub_agent in sub_agents {
        let mut child_ctx = ctx.for_agent(sub_agent.name());
        child_ctx.session_snapshot = session_snapshot.clone();

        let child_events = sub_agent.run(child_ctx)?;
        append_non_partial(&mut session_snapshot, &child_events);
        let should_transfer = child_events
            .iter()
            .any(|event| event.actions.transfer_to_agent.is_some());
        events.extend(child_events);

        if should_transfer {
            break;
        }
    }

    Ok(events)
}

pub(crate) fn append_non_partial(session_snapshot: &mut Session, events: &[Event]) {
    for event in events.iter().filter(|event| !event.partial) {
        session_snapshot
            .state
            .extend(event.actions.state_delta.clone());
        session_snapshot.events.push(event.clone());
    }
}

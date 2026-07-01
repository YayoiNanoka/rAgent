use std::sync::Arc;

use crate::{
    Result,
    agent::{Agent, IntoAgentArc, InvocationContext},
    event::Event,
};

use super::sequential_agent::{append_non_partial, run_sub_agents_once};

pub struct LoopAgent {
    name: String,
    description: String,
    max_iterations: usize,
    sub_agents: Vec<Arc<dyn Agent>>,
}

impl LoopAgent {
    pub fn new<T>(
        name: impl Into<String>,
        description: impl Into<String>,
        max_iterations: usize,
        sub_agents: Vec<T>,
    ) -> Self
    where
        T: IntoAgentArc,
    {
        Self {
            name: name.into(),
            description: description.into(),
            max_iterations,
            sub_agents: sub_agents
                .into_iter()
                .map(IntoAgentArc::into_agent_arc)
                .collect(),
        }
    }
}

impl Agent for LoopAgent {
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
        let mut session_snapshot = ctx.session_snapshot.clone();
        let mut events = Vec::new();

        for _ in 0..self.max_iterations {
            let mut iteration_ctx = ctx.clone();
            iteration_ctx.session_snapshot = session_snapshot.clone();

            let iteration_events = run_sub_agents_once(&self.sub_agents, iteration_ctx)?;
            let should_transfer = iteration_events
                .iter()
                .any(|event| event.actions.transfer_to_agent.is_some());
            append_non_partial(&mut session_snapshot, &iteration_events);
            events.extend(iteration_events);

            if should_transfer {
                break;
            }
        }

        Ok(events)
    }
}

use std::{
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use crate::{
    Error, Result,
    agent::{Agent, InvocationContext, find_agent},
    artifact::{ArtifactFacade, ArtifactService, InMemoryArtifactService},
    content::{Content, Role},
    event::{Event, EventActions},
    memory::{InMemoryMemoryService, MemoryFacade, MemoryService},
    session::{Session, SessionService},
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Runner<S: SessionService> {
    pub app_name: String,
    pub root_agent: Box<dyn Agent>,
    pub session_service: S,
    pub auto_create_session: bool,
    pub artifact_service: Arc<dyn ArtifactService>,
    pub memory_service: Arc<dyn MemoryService>,
}

impl<S: SessionService> Runner<S> {
    pub fn new(
        app_name: impl Into<String>,
        root_agent: Box<dyn Agent>,
        session_service: S,
        auto_create_session: bool,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent,
            session_service,
            auto_create_session,
            artifact_service: Arc::new(InMemoryArtifactService::new()),
            memory_service: Arc::new(InMemoryMemoryService::new()),
        }
    }

    pub fn with_artifact_service(
        app_name: impl Into<String>,
        root_agent: Box<dyn Agent>,
        session_service: S,
        auto_create_session: bool,
        artifact_service: Arc<dyn ArtifactService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent,
            session_service,
            auto_create_session,
            artifact_service,
            memory_service: Arc::new(InMemoryMemoryService::new()),
        }
    }

    pub fn with_memory_service(
        app_name: impl Into<String>,
        root_agent: Box<dyn Agent>,
        session_service: S,
        auto_create_session: bool,
        memory_service: Arc<dyn MemoryService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent,
            session_service,
            auto_create_session,
            artifact_service: Arc::new(InMemoryArtifactService::new()),
            memory_service,
        }
    }

    pub fn with_services(
        app_name: impl Into<String>,
        root_agent: Box<dyn Agent>,
        session_service: S,
        auto_create_session: bool,
        artifact_service: Arc<dyn ArtifactService>,
        memory_service: Arc<dyn MemoryService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent,
            session_service,
            auto_create_session,
            artifact_service,
            memory_service,
        }
    }

    pub fn run(
        &mut self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
    ) -> Result<Vec<Event>> {
        if self
            .session_service
            .get(&self.app_name, user_id, session_id)
            .is_err()
        {
            if self.auto_create_session {
                self.session_service
                    .create(&self.app_name, user_id, session_id)?;
            } else {
                self.session_service
                    .get(&self.app_name, user_id, session_id)?;
            }
        }

        let invocation_id = next_id("invocation");
        let user_event = Event {
            id: next_id("event"),
            invocation_id: invocation_id.clone(),
            branch: None,
            author: "user".to_string(),
            timestamp: SystemTime::now(),
            content: Some(Content {
                role: Role::User,
                parts: user_input.parts.clone(),
            }),
            actions: EventActions::default(),
            partial: false,
        };

        self.session_service.append_event(
            &self.app_name,
            user_id,
            session_id,
            user_event.clone(),
        )?;

        let session_snapshot = self
            .session_service
            .get(&self.app_name, user_id, session_id)?;
        let mut agent_name = self.agent_name_to_run(&session_snapshot);
        let mut agent_events = Vec::new();

        loop {
            let session_snapshot = self
                .session_service
                .get(&self.app_name, user_id, session_id)?;
            let next_events = {
                let agent = find_agent(self.root_agent.as_ref(), &agent_name)
                    .ok_or_else(|| Error::msg(format!("agent not found: {agent_name}")))?;
                let ctx = InvocationContext {
                    app_name: self.app_name.clone(),
                    user_id: user_id.to_string(),
                    session_id: session_id.to_string(),
                    invocation_id: invocation_id.clone(),
                    session_snapshot,
                    agent_name: agent.name().to_string(),
                    user_input: user_input.clone(),
                    artifacts: ArtifactFacade::new(
                        self.app_name.clone(),
                        user_id.to_string(),
                        session_id.to_string(),
                        Arc::clone(&self.artifact_service),
                    ),
                    memory: MemoryFacade::new(
                        self.app_name.clone(),
                        user_id.to_string(),
                        Arc::clone(&self.memory_service),
                    ),
                };

                agent.run(ctx)?
            };

            let transfer_to_agent = last_transfer_target(&next_events);

            for event in &next_events {
                if !event.partial {
                    self.session_service.append_event(
                        &self.app_name,
                        user_id,
                        session_id,
                        event.clone(),
                    )?;
                }
            }
            agent_events.extend(next_events);

            let Some(next_agent_name) = transfer_to_agent else {
                break;
            };

            if find_agent(self.root_agent.as_ref(), &next_agent_name).is_none() {
                return Err(Error::msg(format!("agent not found: {next_agent_name}")));
            }

            agent_name = next_agent_name;
        }

        let mut events = Vec::with_capacity(agent_events.len() + 1);
        events.push(user_event);
        events.extend(agent_events);
        Ok(events)
    }

    fn agent_name_to_run(&self, session: &Session) -> String {
        for event in session.events.iter().rev() {
            if let Some(target) = &event.actions.transfer_to_agent {
                if find_agent(self.root_agent.as_ref(), target).is_some() {
                    return target.clone();
                }
            }

            if event.author != "user"
                && find_agent(self.root_agent.as_ref(), &event.author).is_some()
            {
                return event.author.clone();
            }
        }

        self.root_agent.name().to_string()
    }
}

fn next_id(prefix: &str) -> String {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{id}")
}

fn last_transfer_target(events: &[Event]) -> Option<String> {
    events
        .iter()
        .rev()
        .find_map(|event| event.actions.transfer_to_agent.clone())
}

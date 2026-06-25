pub const MODULE: &str = "runner";

use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use crate::{
    Result,
    agent::{Agent, InvocationContext},
    content::{Content, Role},
    event::{Event, EventActions},
    session::SessionService,
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Runner<S: SessionService> {
    pub app_name: String,
    pub root_agent: Box<dyn Agent>,
    pub session_service: S,
    pub auto_create_session: bool,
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
        let ctx = InvocationContext {
            app_name: self.app_name.clone(),
            user_id: user_id.to_string(),
            session_id: session_id.to_string(),
            invocation_id,
            session_snapshot,
            agent_name: self.root_agent.name().to_string(),
            user_input,
        };

        let agent_events = self.root_agent.run(ctx)?;
        for event in &agent_events {
            if !event.partial {
                self.session_service.append_event(
                    &self.app_name,
                    user_id,
                    session_id,
                    event.clone(),
                )?;
            }
        }

        let mut events = Vec::with_capacity(agent_events.len() + 1);
        events.push(user_event);
        events.extend(agent_events);
        Ok(events)
    }
}

fn next_id(prefix: &str) -> String {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{id}")
}

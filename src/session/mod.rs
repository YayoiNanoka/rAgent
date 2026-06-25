pub const MODULE: &str = "session";

use std::collections::HashMap;

use serde_json::Value;

use crate::{Error, Result, event::Event};

pub type State = HashMap<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub app_name: String,
    pub user_id: String,
    pub id: String,
    pub events: Vec<Event>,
    pub state: State,
}

impl Session {
    pub fn new(
        app_name: impl Into<String>,
        user_id: impl Into<String>,
        id: impl Into<String>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            user_id: user_id.into(),
            id: id.into(),
            events: Vec::new(),
            state: State::new(),
        }
    }
}

pub trait SessionService {
    fn create(&mut self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session>;

    fn get(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session>;

    fn list(&self, app_name: &str, user_id: &str) -> Result<Vec<Session>>;

    fn delete(&mut self, app_name: &str, user_id: &str, session_id: &str) -> Result<()>;

    fn append_event(
        &mut self,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        event: Event,
    ) -> Result<()>;
}

#[derive(Debug, Clone, Default)]
pub struct InMemorySessionService {
    sessions: HashMap<SessionKey, Session>,
}

impl InMemorySessionService {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SessionService for InMemorySessionService {
    fn create(&mut self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        let key = SessionKey::new(app_name, user_id, session_id);
        if self.sessions.contains_key(&key) {
            return Err(Error::msg("session already exists"));
        }

        let session = Session::new(app_name, user_id, session_id);
        self.sessions.insert(key, session.clone());
        Ok(session)
    }

    fn get(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        let key = SessionKey::new(app_name, user_id, session_id);
        self.sessions
            .get(&key)
            .cloned()
            .ok_or_else(|| Error::msg("session not found"))
    }

    fn list(&self, app_name: &str, user_id: &str) -> Result<Vec<Session>> {
        let mut sessions = self
            .sessions
            .values()
            .filter(|session| session.app_name == app_name && session.user_id == user_id)
            .cloned()
            .collect::<Vec<_>>();
        sessions.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(sessions)
    }

    fn delete(&mut self, app_name: &str, user_id: &str, session_id: &str) -> Result<()> {
        let key = SessionKey::new(app_name, user_id, session_id);
        self.sessions
            .remove(&key)
            .map(|_| ())
            .ok_or_else(|| Error::msg("session not found"))
    }

    fn append_event(
        &mut self,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        event: Event,
    ) -> Result<()> {
        let key = SessionKey::new(app_name, user_id, session_id);
        let session = self
            .sessions
            .get_mut(&key)
            .ok_or_else(|| Error::msg("session not found"))?;

        let state_delta = event.actions.state_delta.clone();
        session.events.push(event);
        session.state.extend(state_delta);

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SessionKey {
    app_name: String,
    user_id: String,
    session_id: String,
}

impl SessionKey {
    fn new(app_name: &str, user_id: &str, session_id: &str) -> Self {
        Self {
            app_name: app_name.to_string(),
            user_id: user_id.to_string(),
            session_id: session_id.to_string(),
        }
    }
}

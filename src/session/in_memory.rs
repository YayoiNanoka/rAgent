use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

use serde_json::Map;

use crate::{Error, Result, event::Event};

use super::{Session, SessionService, State, StateScope, state_scope};

#[derive(Debug, Clone, Default)]
pub struct InMemorySessionService {
    sessions: Arc<RwLock<HashMap<SessionKey, Session>>>,
    app_states: Arc<RwLock<HashMap<String, State>>>,
    user_states: Arc<RwLock<HashMap<UserKey, State>>>,
}

impl InMemorySessionService {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SessionService for InMemorySessionService {
    fn create(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        let key = SessionKey::new(app_name, user_id, session_id);
        let mut sessions = self.sessions.write().expect("session lock poisoned");
        if sessions.contains_key(&key) {
            return Err(Error::msg("session already exists"));
        }

        let session = Session::new(app_name, user_id, session_id);
        sessions.insert(key, session.clone());
        Ok(session)
    }

    fn get(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        let key = SessionKey::new(app_name, user_id, session_id);
        let mut session = self
            .sessions
            .read()
            .expect("session lock poisoned")
            .get(&key)
            .cloned()
            .ok_or_else(|| Error::msg("session not found"))?;

        if let Some(app_state) = self
            .app_states
            .read()
            .expect("app state lock poisoned")
            .get(app_name)
        {
            session.state.extend(app_state.clone());
        }
        if let Some(user_state) = self
            .user_states
            .read()
            .expect("user state lock poisoned")
            .get(&UserKey::new(app_name, user_id))
        {
            session.state.extend(user_state.clone());
        }

        Ok(session)
    }

    fn list(&self, app_name: &str, user_id: &str) -> Result<Vec<Session>> {
        let mut sessions = self
            .sessions
            .read()
            .expect("session lock poisoned")
            .values()
            .filter(|session| session.app_name == app_name && session.user_id == user_id)
            .cloned()
            .collect::<Vec<_>>();
        sessions.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(sessions)
    }

    fn delete(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<()> {
        let key = SessionKey::new(app_name, user_id, session_id);
        self.sessions
            .write()
            .expect("session lock poisoned")
            .remove(&key)
            .map(|_| ())
            .ok_or_else(|| Error::msg("session not found"))
    }

    fn append_event(
        &self,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        event: Event,
    ) -> Result<()> {
        let key = SessionKey::new(app_name, user_id, session_id);
        let mut event = event;
        let mut sessions = self.sessions.write().expect("session lock poisoned");
        let session = sessions
            .get_mut(&key)
            .ok_or_else(|| Error::msg("session not found"))?;

        let state_delta = event.actions.state_delta.clone();
        let mut session_delta = State::new();
        let mut app_delta = State::new();
        let mut user_delta = State::new();
        let mut persisted_state_delta = Map::new();

        for (key, value) in state_delta {
            match state_scope(&key) {
                StateScope::App => {
                    app_delta.insert(key.clone(), value.clone());
                    persisted_state_delta.insert(key, value);
                }
                StateScope::User => {
                    user_delta.insert(key.clone(), value.clone());
                    persisted_state_delta.insert(key, value);
                }
                StateScope::Session => {
                    session_delta.insert(key.clone(), value.clone());
                    persisted_state_delta.insert(key, value);
                }
                StateScope::Temp => {}
            }
        }

        if !app_delta.is_empty() {
            self.app_states
                .write()
                .expect("app state lock poisoned")
                .entry(app_name.to_string())
                .or_default()
                .extend(app_delta);
        }
        if !user_delta.is_empty() {
            self.user_states
                .write()
                .expect("user state lock poisoned")
                .entry(UserKey::new(app_name, user_id))
                .or_default()
                .extend(user_delta);
        }

        event.actions.state_delta = persisted_state_delta;
        session.events.push(event);
        session.state.extend(session_delta);

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct SessionKey {
    app_name: String,
    user_id: String,
    session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct UserKey {
    app_name: String,
    user_id: String,
}

impl UserKey {
    fn new(app_name: &str, user_id: &str) -> Self {
        Self {
            app_name: app_name.to_string(),
            user_id: user_id.to_string(),
        }
    }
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

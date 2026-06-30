use std::{collections::HashMap, sync::RwLock};

use crate::{Error, Result, event::Event};

use super::{Session, SessionService};

#[derive(Debug, Default)]
pub struct InMemorySessionService {
    sessions: RwLock<HashMap<SessionKey, Session>>,
}

impl InMemorySessionService {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Clone for InMemorySessionService {
    fn clone(&self) -> Self {
        let sessions = self.sessions.read().expect("session lock poisoned").clone();
        Self {
            sessions: RwLock::new(sessions),
        }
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
        self.sessions
            .read()
            .expect("session lock poisoned")
            .get(&key)
            .cloned()
            .ok_or_else(|| Error::msg("session not found"))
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
        let mut sessions = self.sessions.write().expect("session lock poisoned");
        let session = sessions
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

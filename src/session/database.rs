use crate::{Result, event::Event};

use super::{Session, SessionService};

pub trait SessionStore: Send + Sync {
    fn create(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session>;

    fn get(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session>;

    fn list(&self, app_name: &str, user_id: &str) -> Result<Vec<Session>>;

    fn delete(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<()>;

    fn append_event(
        &self,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        event: Event,
    ) -> Result<()>;
}

pub struct DatabaseSessionService<S: SessionStore> {
    store: S,
}

impl<S: SessionStore> DatabaseSessionService<S> {
    pub fn new(store: S) -> Result<Self> {
        Ok(Self { store })
    }
}

impl<S: SessionStore> SessionService for DatabaseSessionService<S> {
    fn create(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        self.store.create(app_name, user_id, session_id)
    }

    fn get(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<Session> {
        self.store.get(app_name, user_id, session_id)
    }

    fn list(&self, app_name: &str, user_id: &str) -> Result<Vec<Session>> {
        self.store.list(app_name, user_id)
    }

    fn delete(&self, app_name: &str, user_id: &str, session_id: &str) -> Result<()> {
        self.store.delete(app_name, user_id, session_id)
    }

    fn append_event(
        &self,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        event: Event,
    ) -> Result<()> {
        self.store
            .append_event(app_name, user_id, session_id, event)
    }
}

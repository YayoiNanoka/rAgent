use crate::{Result, event::Event};

use super::Session;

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

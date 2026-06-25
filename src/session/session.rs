use crate::event::Event;

use super::State;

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

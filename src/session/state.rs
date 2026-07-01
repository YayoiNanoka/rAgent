use std::collections::HashMap;

use serde_json::Value;

pub type State = HashMap<String, Value>;

pub const APP_STATE_PREFIX: &str = "app:";
pub const USER_STATE_PREFIX: &str = "user:";
pub const TEMP_STATE_PREFIX: &str = "temp:";
pub const SESSION_STATE_PREFIX: &str = "";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateScope {
    App,
    User,
    Temp,
    Session,
}

pub fn state_scope(key: &str) -> StateScope {
    if key.starts_with(APP_STATE_PREFIX) {
        StateScope::App
    } else if key.starts_with(USER_STATE_PREFIX) {
        StateScope::User
    } else if key.starts_with(TEMP_STATE_PREFIX) {
        StateScope::Temp
    } else {
        StateScope::Session
    }
}

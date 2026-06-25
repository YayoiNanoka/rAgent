pub const MODULE: &str = "event";

use std::time::SystemTime;

use serde_json::{Map, Value};

use crate::content::{Content, Part, Role};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    UserMessage,
    ModelToolCall,
    ToolResponse,
    ModelResponse,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub id: String,
    pub invocation_id: String,
    pub author: String,
    pub timestamp: SystemTime,
    pub content: Option<Content>,
    pub actions: EventActions,
    pub partial: bool,
}

impl Event {
    pub fn kind(&self) -> EventKind {
        let Some(content) = &self.content else {
            return EventKind::Unknown;
        };

        if content
            .parts
            .iter()
            .any(|part| matches!(part, Part::ToolCall(_)))
        {
            return EventKind::ModelToolCall;
        }

        if content
            .parts
            .iter()
            .any(|part| matches!(part, Part::ToolResponse(_)))
        {
            return EventKind::ToolResponse;
        }

        match content.role {
            Role::User => EventKind::UserMessage,
            Role::Model => EventKind::ModelResponse,
            Role::Tool => EventKind::ToolResponse,
        }
    }

    pub fn is_final_response(&self) -> bool {
        if self.actions.skip_summarization {
            return true;
        }

        if self.partial {
            return false;
        }

        let Some(content) = &self.content else {
            return false;
        };

        !content
            .parts
            .iter()
            .any(|part| matches!(part, Part::ToolCall(_) | Part::ToolResponse(_)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EventActions {
    pub state_delta: Map<String, Value>,
    pub transfer_to_agent: Option<String>,
    pub skip_summarization: bool,
}

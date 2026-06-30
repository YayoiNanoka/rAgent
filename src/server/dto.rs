use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, time::SystemTime};

use crate::{
    content::{Content, Part, Role, ToolCall, ToolResponse},
    event::{Event, EventActions},
    tool::ToolConfirmation,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateSessionRequest {
    pub user_id: String,
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SendMessageRequest {
    pub user_id: String,
    pub session_id: String,
    pub message: ContentDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentDto {
    pub role: String,
    pub parts: Vec<PartDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PartDto {
    Text {
        text: String,
    },
    ToolCall {
        id: String,
        name: String,
        args: Value,
    },
    ToolResponse {
        call_id: String,
        name: String,
        result: Value,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventActionsDto {
    pub state_delta: serde_json::Map<String, Value>,
    pub artifact_delta: HashMap<String, i64>,
    pub requested_tool_confirmations: HashMap<String, ToolConfirmation>,
    pub long_running_tool_ids: Vec<String>,
    pub transfer_to_agent: Option<String>,
    pub skip_summarization: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventResponse {
    pub id: String,
    pub invocation_id: String,
    pub branch: Option<String>,
    pub author: String,
    pub timestamp: String,
    pub partial: bool,
    pub content: Option<ContentDto>,
    pub actions: EventActionsDto,
}

impl ContentDto {
    pub fn into_content(self) -> Content {
        Content {
            role: role_from_str(&self.role),
            parts: self.parts.into_iter().map(PartDto::into_part).collect(),
        }
    }

    pub fn from_content(content: &Content) -> Self {
        Self {
            role: role_to_str(&content.role).to_string(),
            parts: content.parts.iter().map(PartDto::from_part).collect(),
        }
    }
}

impl PartDto {
    pub fn into_part(self) -> Part {
        match self {
            PartDto::Text { text } => Part::Text(text),
            PartDto::ToolCall { id, name, args } => Part::ToolCall(ToolCall { id, name, args }),
            PartDto::ToolResponse {
                call_id,
                name,
                result,
            } => Part::ToolResponse(ToolResponse {
                call_id,
                name,
                result,
            }),
        }
    }

    pub fn from_part(part: &Part) -> Self {
        match part {
            Part::Text(text) => PartDto::Text { text: text.clone() },
            Part::ToolCall(call) => PartDto::ToolCall {
                id: call.id.clone(),
                name: call.name.clone(),
                args: call.args.clone(),
            },
            Part::ToolResponse(response) => PartDto::ToolResponse {
                call_id: response.call_id.clone(),
                name: response.name.clone(),
                result: response.result.clone(),
            },
        }
    }
}

impl EventActionsDto {
    pub fn from_actions(actions: &EventActions) -> Self {
        Self {
            state_delta: actions.state_delta.clone(),
            artifact_delta: actions.artifact_delta.clone(),
            requested_tool_confirmations: actions.requested_tool_confirmations.clone(),
            long_running_tool_ids: actions.long_running_tool_ids.clone(),
            transfer_to_agent: actions.transfer_to_agent.clone(),
            skip_summarization: actions.skip_summarization,
        }
    }
}

impl EventResponse {
    pub fn from_event(event: &Event) -> Self {
        Self {
            id: event.id.clone(),
            invocation_id: event.invocation_id.clone(),
            branch: event.branch.clone(),
            author: event.author.clone(),
            timestamp: system_time_to_rfc3339(event.timestamp),
            partial: event.partial,
            content: event.content.as_ref().map(ContentDto::from_content),
            actions: EventActionsDto::from_actions(&event.actions),
        }
    }
}

fn role_to_str(role: &Role) -> &'static str {
    match role {
        Role::User => "user",
        Role::Model => "model",
        Role::Tool => "tool",
    }
}

fn role_from_str(role: &str) -> Role {
    match role {
        "model" => Role::Model,
        "tool" => Role::Tool,
        _ => Role::User,
    }
}

fn system_time_to_rfc3339(time: SystemTime) -> String {
    let datetime: DateTime<Utc> = time.into();
    datetime.to_rfc3339()
}

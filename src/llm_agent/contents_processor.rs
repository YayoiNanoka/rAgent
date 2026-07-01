use crate::{
    content::{Content, Part, Role},
    event::Event,
};

use super::IncludeContents;

pub(crate) fn build_contents(
    include_contents: IncludeContents,
    agent_name: &str,
    events: &[Event],
) -> Vec<Content> {
    match include_contents {
        IncludeContents::Default => build_contents_default(agent_name, events),
        IncludeContents::None => build_contents_current_turn(agent_name, events),
    }
}

fn build_contents_current_turn(agent_name: &str, events: &[Event]) -> Vec<Content> {
    let start = events
        .iter()
        .rposition(|event| starts_current_turn(agent_name, event))
        .unwrap_or(0);

    build_contents_default(agent_name, &events[start..])
}

fn build_contents_default(agent_name: &str, events: &[Event]) -> Vec<Content> {
    events
        .iter()
        .filter(|event| !event.partial)
        .filter_map(|event| content_for_event(agent_name, event))
        .collect()
}

fn starts_current_turn(agent_name: &str, event: &Event) -> bool {
    event.author == "user" || is_foreign_agent_event(agent_name, event)
}

fn content_for_event(agent_name: &str, event: &Event) -> Option<Content> {
    let content = event.content.as_ref()?;
    if is_foreign_agent_event(agent_name, event) {
        return Some(convert_foreign_event(event, content));
    }

    Some(content.clone())
}

fn is_foreign_agent_event(agent_name: &str, event: &Event) -> bool {
    let Some(content) = &event.content else {
        return false;
    };

    event.author != agent_name && event.author != "user" && content.role != Role::Tool
}

fn convert_foreign_event(event: &Event, content: &Content) -> Content {
    let mut lines = vec!["For context:".to_string()];
    for part in &content.parts {
        match part {
            Part::Text(text) => lines.push(format!("[{}] said: {}", event.author, text)),
            Part::ToolCall(tool_call) => lines.push(format!(
                "[{}] called tool `{}` with parameters: {}",
                event.author, tool_call.name, tool_call.args
            )),
            Part::ToolResponse(tool_response) => lines.push(format!(
                "[{}] `{}` tool returned result: {}",
                event.author, tool_response.name, tool_response.result
            )),
        }
    }

    Content {
        role: Role::User,
        parts: vec![Part::Text(lines.join("\n"))],
    }
}

use crate::{event::EventActions, session::Session};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolContext {
    pub invocation_id: String,
    pub session_snapshot: Session,
    pub actions: EventActions,
}

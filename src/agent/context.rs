use crate::{content::Content, session::Session};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationContext {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub invocation_id: String,
    pub session_snapshot: Session,
    pub agent_name: String,
    pub user_input: Content,
}

impl InvocationContext {
    pub fn for_agent(&self, agent_name: impl Into<String>) -> Self {
        let mut ctx = self.clone();
        ctx.agent_name = agent_name.into();
        ctx
    }
}

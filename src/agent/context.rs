use std::sync::Arc;

use crate::{
    artifact::ArtifactFacade, content::Content, memory::MemoryFacade, plugin::PluginManager,
    session::Session, telemetry::Telemetry,
};

#[derive(Clone)]
pub struct InvocationContext {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub invocation_id: String,
    pub session_snapshot: Session,
    pub agent_name: String,
    pub parent_agent_name: Option<String>,
    pub peer_agent_names: Vec<String>,
    pub user_input: Content,
    pub artifacts: ArtifactFacade,
    pub memory: MemoryFacade,
    pub plugin_manager: PluginManager,
    pub telemetry: Arc<dyn Telemetry>,
}

impl InvocationContext {
    pub fn for_agent(&self, agent_name: impl Into<String>) -> Self {
        let mut ctx = self.clone();
        ctx.agent_name = agent_name.into();
        ctx.parent_agent_name = None;
        ctx.peer_agent_names = Vec::new();
        ctx
    }
}

use std::{collections::HashSet, sync::Arc};

use crate::{Result, agent::InvocationContext, session::Session};

use super::Tool;

#[derive(Debug, Clone)]
pub struct ToolsetContext {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub invocation_id: String,
    pub agent_name: String,
    pub session_snapshot: Session,
}

impl ToolsetContext {
    pub fn new(ctx: &InvocationContext, session_snapshot: &Session) -> Self {
        Self {
            app_name: ctx.app_name.clone(),
            user_id: ctx.user_id.clone(),
            session_id: ctx.session_id.clone(),
            invocation_id: ctx.invocation_id.clone(),
            agent_name: ctx.agent_name.clone(),
            session_snapshot: session_snapshot.clone(),
        }
    }

    pub fn for_test() -> Self {
        Self {
            app_name: "test_app".to_string(),
            user_id: "test_user".to_string(),
            session_id: "test_session".to_string(),
            invocation_id: "test_invocation".to_string(),
            agent_name: "test_agent".to_string(),
            session_snapshot: Session::new("test_app", "test_user", "test_session"),
        }
    }
}

pub trait Toolset: Send + Sync {
    fn name(&self) -> &str;

    fn tools(&self, ctx: &ToolsetContext) -> Result<Vec<Arc<dyn Tool>>>;
}

pub type ToolPredicate = Arc<dyn Fn(&ToolsetContext, &dyn Tool) -> bool + Send + Sync>;

pub fn allowed_tools_predicate<I, S>(allowed_tools: I) -> ToolPredicate
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let allowed = allowed_tools
        .into_iter()
        .map(Into::into)
        .collect::<HashSet<_>>();

    Arc::new(move |_ctx, tool| allowed.contains(tool.name()))
}

pub fn filter_toolset(
    toolset: Arc<dyn Toolset>,
    predicate: ToolPredicate,
) -> Arc<dyn Toolset> {
    Arc::new(FilterToolset { toolset, predicate })
}

pub struct StaticToolset {
    name: String,
    tools: Vec<Arc<dyn Tool>>,
}

impl StaticToolset {
    pub fn new(name: impl Into<String>, tools: Vec<Arc<dyn Tool>>) -> Self {
        Self {
            name: name.into(),
            tools,
        }
    }
}

impl Toolset for StaticToolset {
    fn name(&self) -> &str {
        &self.name
    }

    fn tools(&self, _ctx: &ToolsetContext) -> Result<Vec<Arc<dyn Tool>>> {
        Ok(self.tools.clone())
    }
}

struct FilterToolset {
    toolset: Arc<dyn Toolset>,
    predicate: ToolPredicate,
}

impl Toolset for FilterToolset {
    fn name(&self) -> &str {
        self.toolset.name()
    }

    fn tools(&self, ctx: &ToolsetContext) -> Result<Vec<Arc<dyn Tool>>> {
        Ok(self
            .toolset
            .tools(ctx)?
            .into_iter()
            .filter(|tool| (self.predicate)(ctx, tool.as_ref()))
            .collect())
    }
}

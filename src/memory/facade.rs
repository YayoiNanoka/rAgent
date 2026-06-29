use std::{fmt, sync::Arc};

use crate::{Result, session::Session};

use super::{InMemoryMemoryService, MemoryService, SearchMemoryRequest, SearchMemoryResponse};

#[derive(Clone)]
pub struct MemoryFacade {
    app_name: String,
    user_id: String,
    service: Arc<dyn MemoryService>,
}

impl MemoryFacade {
    pub fn new(
        app_name: impl Into<String>,
        user_id: impl Into<String>,
        service: Arc<dyn MemoryService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            user_id: user_id.into(),
            service,
        }
    }

    pub fn new_in_memory(app_name: impl Into<String>, user_id: impl Into<String>) -> Self {
        Self::new(app_name, user_id, Arc::new(InMemoryMemoryService::new()))
    }

    pub fn add_session_to_memory(&self, session: Session) -> Result<()> {
        self.service.add_session_to_memory(session)
    }

    pub fn search(&self, query: impl Into<String>) -> Result<SearchMemoryResponse> {
        self.service.search_memory(SearchMemoryRequest {
            app_name: self.app_name.clone(),
            user_id: self.user_id.clone(),
            query: query.into(),
        })
    }
}

impl fmt::Debug for MemoryFacade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryFacade")
            .field("app_name", &self.app_name)
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}

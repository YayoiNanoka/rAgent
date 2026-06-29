use std::{fmt, sync::Arc};

use crate::Result;

use super::{
    Artifact, ArtifactService, InMemoryArtifactService, ListArtifactsRequest,
    ListArtifactsResponse, LoadArtifactRequest, LoadArtifactResponse, SaveArtifactRequest,
    SaveArtifactResponse,
};

#[derive(Clone)]
pub struct ArtifactFacade {
    app_name: String,
    user_id: String,
    session_id: String,
    service: Arc<dyn ArtifactService>,
}

impl ArtifactFacade {
    pub fn new(
        app_name: impl Into<String>,
        user_id: impl Into<String>,
        session_id: impl Into<String>,
        service: Arc<dyn ArtifactService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            user_id: user_id.into(),
            session_id: session_id.into(),
            service,
        }
    }

    pub fn new_in_memory(
        app_name: impl Into<String>,
        user_id: impl Into<String>,
        session_id: impl Into<String>,
    ) -> Self {
        Self::new(
            app_name,
            user_id,
            session_id,
            Arc::new(InMemoryArtifactService::new()),
        )
    }

    pub fn save(
        &self,
        name: impl Into<String>,
        artifact: Artifact,
    ) -> Result<SaveArtifactResponse> {
        self.service.save(SaveArtifactRequest {
            app_name: self.app_name.clone(),
            user_id: self.user_id.clone(),
            session_id: self.session_id.clone(),
            name: name.into(),
            artifact,
            version: None,
        })
    }

    pub fn load(&self, name: impl Into<String>) -> Result<LoadArtifactResponse> {
        self.service.load(LoadArtifactRequest {
            app_name: self.app_name.clone(),
            user_id: self.user_id.clone(),
            session_id: self.session_id.clone(),
            name: name.into(),
            version: None,
        })
    }

    pub fn load_version(
        &self,
        name: impl Into<String>,
        version: i64,
    ) -> Result<LoadArtifactResponse> {
        self.service.load_version(
            LoadArtifactRequest {
                app_name: self.app_name.clone(),
                user_id: self.user_id.clone(),
                session_id: self.session_id.clone(),
                name: name.into(),
                version: None,
            },
            version,
        )
    }

    pub fn list(&self) -> Result<ListArtifactsResponse> {
        self.service.list(ListArtifactsRequest {
            app_name: self.app_name.clone(),
            user_id: self.user_id.clone(),
            session_id: self.session_id.clone(),
        })
    }
}

impl fmt::Debug for ArtifactFacade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArtifactFacade")
            .field("app_name", &self.app_name)
            .field("user_id", &self.user_id)
            .field("session_id", &self.session_id)
            .finish_non_exhaustive()
    }
}

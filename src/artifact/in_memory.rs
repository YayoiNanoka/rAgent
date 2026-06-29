use std::{
    collections::{HashMap, HashSet},
    sync::RwLock,
};

use crate::{Error, Result};

use super::{
    Artifact, ArtifactService, ListArtifactsRequest, ListArtifactsResponse, LoadArtifactRequest,
    LoadArtifactResponse, SaveArtifactRequest, SaveArtifactResponse,
};

#[derive(Debug, Default)]
pub struct InMemoryArtifactService {
    artifacts: RwLock<HashMap<ArtifactKey, Artifact>>,
}

impl InMemoryArtifactService {
    pub fn new() -> Self {
        Self::default()
    }

    fn latest_version(
        artifacts: &HashMap<ArtifactKey, Artifact>,
        app_name: &str,
        user_id: &str,
        session_id: &str,
        name: &str,
    ) -> Option<i64> {
        artifacts
            .keys()
            .filter(|key| {
                key.app_name == app_name
                    && key.user_id == user_id
                    && key.session_id == session_id
                    && key.name == name
            })
            .map(|key| key.version)
            .max()
    }
}

impl ArtifactService for InMemoryArtifactService {
    fn save(&self, request: SaveArtifactRequest) -> Result<SaveArtifactResponse> {
        request.validate()?;

        let mut artifacts = self
            .artifacts
            .write()
            .map_err(|_| Error::msg("artifact service lock poisoned"))?;
        let version = match request.version {
            Some(version) => version,
            None => {
                Self::latest_version(
                    &artifacts,
                    &request.app_name,
                    &request.user_id,
                    &request.session_id,
                    &request.name,
                )
                .unwrap_or(0)
                    + 1
            }
        };
        let key = ArtifactKey::new(
            &request.app_name,
            &request.user_id,
            &request.session_id,
            &request.name,
            version,
        );

        artifacts.insert(key, request.artifact);

        Ok(SaveArtifactResponse { version })
    }

    fn load(&self, request: LoadArtifactRequest) -> Result<LoadArtifactResponse> {
        request.validate()?;

        let artifacts = self
            .artifacts
            .read()
            .map_err(|_| Error::msg("artifact service lock poisoned"))?;
        let version = match request.version {
            Some(version) => version,
            None => Self::latest_version(
                &artifacts,
                &request.app_name,
                &request.user_id,
                &request.session_id,
                &request.name,
            )
            .ok_or_else(|| Error::msg("artifact not found"))?,
        };
        let key = ArtifactKey::new(
            &request.app_name,
            &request.user_id,
            &request.session_id,
            &request.name,
            version,
        );

        let artifact = artifacts
            .get(&key)
            .cloned()
            .ok_or_else(|| Error::msg("artifact not found"))?;

        Ok(LoadArtifactResponse { artifact, version })
    }

    fn list(&self, request: ListArtifactsRequest) -> Result<ListArtifactsResponse> {
        request.validate()?;

        let artifacts = self
            .artifacts
            .read()
            .map_err(|_| Error::msg("artifact service lock poisoned"))?;
        let mut names = artifacts
            .keys()
            .filter(|key| {
                key.app_name == request.app_name
                    && key.user_id == request.user_id
                    && key.session_id == request.session_id
            })
            .map(|key| key.name.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();

        names.sort();

        Ok(ListArtifactsResponse { names })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ArtifactKey {
    app_name: String,
    user_id: String,
    session_id: String,
    name: String,
    version: i64,
}

impl ArtifactKey {
    fn new(app_name: &str, user_id: &str, session_id: &str, name: &str, version: i64) -> Self {
        Self {
            app_name: app_name.to_string(),
            user_id: user_id.to_string(),
            session_id: session_id.to_string(),
            name: name.to_string(),
            version,
        }
    }
}

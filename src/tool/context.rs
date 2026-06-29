use crate::{
    Result,
    artifact::{Artifact, ArtifactFacade},
    event::EventActions,
    memory::{MemoryEntry, MemoryFacade},
    session::Session,
};

#[derive(Debug, Clone)]
pub struct ToolContext {
    pub invocation_id: String,
    pub session_snapshot: Session,
    pub actions: EventActions,
    pub artifacts: ArtifactFacade,
    pub memory: MemoryFacade,
}

impl ToolContext {
    pub fn save_artifact(&mut self, name: impl Into<String>, artifact: Artifact) -> Result<i64> {
        let name = name.into();
        let response = self.artifacts.save(name.clone(), artifact)?;
        self.actions.artifact_delta.insert(name, response.version);
        Ok(response.version)
    }

    pub fn load_artifact(&self, name: impl Into<String>) -> Result<Artifact> {
        Ok(self.artifacts.load(name)?.artifact)
    }

    pub fn load_artifact_version(&self, name: impl Into<String>, version: i64) -> Result<Artifact> {
        Ok(self.artifacts.load_version(name, version)?.artifact)
    }

    pub fn search_memory(&self, query: impl Into<String>) -> Result<Vec<MemoryEntry>> {
        Ok(self.memory.search(query)?.memories)
    }
}

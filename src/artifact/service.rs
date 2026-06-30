use crate::Result;

use super::{
    ListArtifactsRequest, ListArtifactsResponse, LoadArtifactRequest, LoadArtifactResponse,
    SaveArtifactRequest, SaveArtifactResponse,
};

pub trait ArtifactService: Send + Sync {
    fn save(&self, request: SaveArtifactRequest) -> Result<SaveArtifactResponse>;

    fn load(&self, request: LoadArtifactRequest) -> Result<LoadArtifactResponse>;

    fn list(&self, request: ListArtifactsRequest) -> Result<ListArtifactsResponse>;

    fn load_version(
        &self,
        mut request: LoadArtifactRequest,
        version: i64,
    ) -> Result<LoadArtifactResponse> {
        request.version = Some(version);
        self.load(request)
    }
}

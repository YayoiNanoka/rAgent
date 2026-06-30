use super::Artifact;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveArtifactRequest {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub name: String,
    pub artifact: Artifact,
    pub version: Option<i64>,
}

impl SaveArtifactRequest {
    pub fn validate(&self) -> crate::Result<()> {
        validate_scope(&self.app_name, &self.user_id, &self.session_id)?;
        validate_name(&self.name)?;

        if self.artifact.mime_type.is_empty() {
            return Err(crate::Error::msg("artifact mime_type is required"));
        }

        if let Some(version) = self.version {
            if version <= 0 {
                return Err(crate::Error::msg("artifact version must be positive"));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveArtifactResponse {
    pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadArtifactRequest {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub name: String,
    pub version: Option<i64>,
}

impl LoadArtifactRequest {
    pub fn validate(&self) -> crate::Result<()> {
        validate_scope(&self.app_name, &self.user_id, &self.session_id)?;
        validate_name(&self.name)?;

        if let Some(version) = self.version {
            if version <= 0 {
                return Err(crate::Error::msg("artifact version must be positive"));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadArtifactResponse {
    pub artifact: Artifact,
    pub version: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListArtifactsRequest {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
}

impl ListArtifactsRequest {
    pub fn validate(&self) -> crate::Result<()> {
        validate_scope(&self.app_name, &self.user_id, &self.session_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListArtifactsResponse {
    pub names: Vec<String>,
}

fn validate_scope(app_name: &str, user_id: &str, session_id: &str) -> crate::Result<()> {
    if app_name.is_empty() {
        return Err(crate::Error::msg("artifact app_name is required"));
    }
    if user_id.is_empty() {
        return Err(crate::Error::msg("artifact user_id is required"));
    }
    if session_id.is_empty() {
        return Err(crate::Error::msg("artifact session_id is required"));
    }
    Ok(())
}

fn validate_name(name: &str) -> crate::Result<()> {
    if name.is_empty() {
        return Err(crate::Error::msg("artifact name is required"));
    }

    if name.contains('/') || name.contains('\\') {
        return Err(crate::Error::msg(
            "artifact name cannot contain path separators",
        ));
    }

    Ok(())
}

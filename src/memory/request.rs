use super::MemoryEntry;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMemoryRequest {
    pub app_name: String,
    pub user_id: String,
    pub query: String,
}

impl SearchMemoryRequest {
    pub fn validate(&self) -> crate::Result<()> {
        if self.app_name.is_empty() {
            return Err(crate::Error::msg("memory app_name is required"));
        }
        if self.user_id.is_empty() {
            return Err(crate::Error::msg("memory user_id is required"));
        }
        if self.query.is_empty() {
            return Err(crate::Error::msg("memory query is required"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchMemoryResponse {
    pub memories: Vec<MemoryEntry>,
}

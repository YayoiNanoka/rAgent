use crate::{Result, session::Session};

use super::{SearchMemoryRequest, SearchMemoryResponse};

pub trait MemoryService: Send + Sync {
    fn add_session_to_memory(&self, session: Session) -> Result<()>;

    fn search_memory(&self, request: SearchMemoryRequest) -> Result<SearchMemoryResponse>;
}

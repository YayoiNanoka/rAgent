use std::time::SystemTime;

use crate::content::Content;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryEntry {
    pub id: String,
    pub author: String,
    pub content: Content,
    pub timestamp: SystemTime,
}

use std::{
    collections::{HashMap, HashSet},
    sync::RwLock,
};

use crate::{
    Error, Result,
    content::{Content, Part},
    session::Session,
};

use super::{MemoryEntry, MemoryService, SearchMemoryRequest, SearchMemoryResponse};

#[derive(Debug, Default)]
pub struct InMemoryMemoryService {
    memories: RwLock<HashMap<MemoryKey, Vec<StoredMemory>>>,
}

impl InMemoryMemoryService {
    pub fn new() -> Self {
        Self::default()
    }
}

impl MemoryService for InMemoryMemoryService {
    fn add_session_to_memory(&self, session: Session) -> Result<()> {
        let memories = session
            .events
            .into_iter()
            .filter(|event| !event.partial)
            .filter_map(|event| {
                let content = event.content?;
                let words = words_from_content(&content);
                if words.is_empty() {
                    return None;
                }

                Some(StoredMemory {
                    entry: MemoryEntry {
                        id: event.id,
                        author: event.author,
                        content,
                        timestamp: event.timestamp,
                    },
                    words,
                })
            })
            .collect::<Vec<_>>();
        let key = MemoryKey {
            app_name: session.app_name,
            user_id: session.user_id,
        };
        let mut store = self
            .memories
            .write()
            .map_err(|_| Error::msg("memory service lock poisoned"))?;

        store.insert(key, memories);
        Ok(())
    }

    fn search_memory(&self, request: SearchMemoryRequest) -> Result<SearchMemoryResponse> {
        request.validate()?;

        let query_words = extract_words(&request.query);
        if query_words.is_empty() {
            return Ok(SearchMemoryResponse::default());
        }

        let key = MemoryKey {
            app_name: request.app_name,
            user_id: request.user_id,
        };
        let store = self
            .memories
            .read()
            .map_err(|_| Error::msg("memory service lock poisoned"))?;
        let Some(memories) = store.get(&key) else {
            return Ok(SearchMemoryResponse::default());
        };

        let matches = memories
            .iter()
            .filter(|memory| intersects(&memory.words, &query_words))
            .map(|memory| memory.entry.clone())
            .collect();

        Ok(SearchMemoryResponse { memories: matches })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct MemoryKey {
    app_name: String,
    user_id: String,
}

#[derive(Debug, Clone)]
struct StoredMemory {
    entry: MemoryEntry,
    words: HashSet<String>,
}

fn words_from_content(content: &Content) -> HashSet<String> {
    content
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .flat_map(extract_words)
        .collect()
}

fn extract_words(text: &str) -> HashSet<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect()
}

fn intersects(left: &HashSet<String>, right: &HashSet<String>) -> bool {
    if left.len() < right.len() {
        left.iter().any(|word| right.contains(word))
    } else {
        right.iter().any(|word| left.contains(word))
    }
}

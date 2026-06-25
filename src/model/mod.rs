pub const MODULE: &str = "model";

use std::{cell::RefCell, rc::Rc};

use crate::Result;
use crate::content::Content;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmRequest {
    pub model: String,
    pub system_prompt: Option<String>,
    pub contents: Vec<Content>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LlmResponse {
    pub content: Option<Content>,
    pub partial: bool,
}

pub trait Model {
    fn name(&self) -> &str;

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelConfig {
    pub provider: String,
    pub protocol: String,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
}

#[derive(Clone)]
pub struct FakeModel {
    name: String,
    response: LlmResponse,
    requests: Rc<RefCell<Vec<LlmRequest>>>,
}

impl FakeModel {
    pub fn new(name: impl Into<String>, response: LlmResponse) -> Self {
        Self {
            name: name.into(),
            response,
            requests: Rc::new(RefCell::new(Vec::new())),
        }
    }

    pub fn requests(&self) -> Vec<LlmRequest> {
        self.requests.borrow().clone()
    }
}

impl Model for FakeModel {
    fn name(&self) -> &str {
        &self.name
    }

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse> {
        self.requests.borrow_mut().push(request);
        Ok(self.response.clone())
    }
}

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use crate::Result;

use super::{LlmRequest, LlmResponse, LlmResponseStream, Model};

#[derive(Clone)]
pub struct FakeModel {
    name: String,
    default_response: LlmResponse,
    responses: Arc<Mutex<VecDeque<LlmResponse>>>,
    stream_responses: Arc<Mutex<VecDeque<LlmResponse>>>,
    requests: Arc<Mutex<Vec<LlmRequest>>>,
}

impl FakeModel {
    pub fn new(name: impl Into<String>, response: LlmResponse) -> Self {
        Self {
            name: name.into(),
            default_response: response,
            responses: Arc::new(Mutex::new(VecDeque::new())),
            stream_responses: Arc::new(Mutex::new(VecDeque::new())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn new_sequence(name: impl Into<String>, responses: Vec<LlmResponse>) -> Self {
        let default_response = responses.last().cloned().unwrap_or(LlmResponse {
            content: None,
            partial: false,
        });

        Self {
            name: name.into(),
            default_response,
            responses: Arc::new(Mutex::new(VecDeque::from(responses))),
            stream_responses: Arc::new(Mutex::new(VecDeque::new())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn new_stream(name: impl Into<String>, responses: Vec<LlmResponse>) -> Self {
        let default_response = responses.last().cloned().unwrap_or(LlmResponse {
            content: None,
            partial: false,
        });

        Self {
            name: name.into(),
            default_response,
            responses: Arc::new(Mutex::new(VecDeque::new())),
            stream_responses: Arc::new(Mutex::new(VecDeque::from(responses))),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn requests(&self) -> Vec<LlmRequest> {
        self.requests
            .lock()
            .expect("fake model lock poisoned")
            .clone()
    }
}

impl Model for FakeModel {
    fn name(&self) -> &str {
        &self.name
    }

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse> {
        self.requests
            .lock()
            .expect("fake model lock poisoned")
            .push(request);
        Ok(self
            .responses
            .lock()
            .expect("fake model lock poisoned")
            .pop_front()
            .unwrap_or_else(|| self.default_response.clone()))
    }

    fn generate_stream(&self, request: LlmRequest) -> LlmResponseStream<'_> {
        if self
            .stream_responses
            .lock()
            .expect("fake model lock poisoned")
            .is_empty()
        {
            return Box::new(std::iter::once(self.generate(request)));
        }

        self.requests
            .lock()
            .expect("fake model lock poisoned")
            .push(request);
        let responses = self
            .stream_responses
            .lock()
            .expect("fake model lock poisoned")
            .drain(..)
            .map(Ok)
            .collect::<Vec<_>>();
        Box::new(responses.into_iter())
    }
}

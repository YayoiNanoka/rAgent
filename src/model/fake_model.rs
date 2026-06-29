use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use crate::Result;

use super::{LlmRequest, LlmResponse, LlmResponseStream, Model};

#[derive(Clone)]
pub struct FakeModel {
    name: String,
    default_response: LlmResponse,
    responses: Rc<RefCell<VecDeque<LlmResponse>>>,
    stream_responses: Rc<RefCell<VecDeque<LlmResponse>>>,
    requests: Rc<RefCell<Vec<LlmRequest>>>,
}

impl FakeModel {
    pub fn new(name: impl Into<String>, response: LlmResponse) -> Self {
        Self {
            name: name.into(),
            default_response: response,
            responses: Rc::new(RefCell::new(VecDeque::new())),
            stream_responses: Rc::new(RefCell::new(VecDeque::new())),
            requests: Rc::new(RefCell::new(Vec::new())),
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
            responses: Rc::new(RefCell::new(VecDeque::from(responses))),
            stream_responses: Rc::new(RefCell::new(VecDeque::new())),
            requests: Rc::new(RefCell::new(Vec::new())),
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
            responses: Rc::new(RefCell::new(VecDeque::new())),
            stream_responses: Rc::new(RefCell::new(VecDeque::from(responses))),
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
        Ok(self
            .responses
            .borrow_mut()
            .pop_front()
            .unwrap_or_else(|| self.default_response.clone()))
    }

    fn generate_stream(&self, request: LlmRequest) -> LlmResponseStream<'_> {
        if self.stream_responses.borrow().is_empty() {
            return Box::new(std::iter::once(self.generate(request)));
        }

        self.requests.borrow_mut().push(request);
        let responses = self
            .stream_responses
            .borrow_mut()
            .drain(..)
            .map(Ok)
            .collect::<Vec<_>>();
        Box::new(responses.into_iter())
    }
}

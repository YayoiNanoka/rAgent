use crate::Result;

use super::{LlmRequest, LlmResponse, LlmResponseStream, llm_response_stream_from_result};

pub trait Model: Send + Sync {
    fn name(&self) -> &str;

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse>;

    fn generate_stream(&self, request: LlmRequest) -> LlmResponseStream<'_> {
        llm_response_stream_from_result(self.generate(request))
    }
}

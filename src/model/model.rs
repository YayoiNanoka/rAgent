use crate::Result;

use super::{
    AsyncLlmResponseStream, LlmRequest, LlmResponse, LlmResponseStream,
    llm_response_stream_from_result,
};

pub trait Model: Send + Sync {
    fn name(&self) -> &str;

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse>;

    fn generate_stream(&self, request: LlmRequest) -> LlmResponseStream<'_> {
        llm_response_stream_from_result(self.generate(request))
    }

    fn generate_async_stream(&self, request: LlmRequest) -> AsyncLlmResponseStream<'_> {
        let responses = self.generate_stream(request).collect::<Vec<_>>();
        Box::pin(futures_util::stream::iter(responses))
    }
}

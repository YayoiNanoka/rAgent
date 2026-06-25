use crate::Result;

use super::{LlmRequest, LlmResponse};

pub trait Model {
    fn name(&self) -> &str;

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse>;
}

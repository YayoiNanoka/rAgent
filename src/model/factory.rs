use crate::{Error, Result};

use super::{Model, ModelConfig, OpenAiCompatibleModel};

pub trait ModelFactory: Send + Sync {
    fn create(&self, config: ModelConfig) -> Result<Box<dyn Model>>;
}

#[derive(Debug, Default, Clone)]
pub struct DefaultModelFactory;

impl DefaultModelFactory {
    pub fn new() -> Self {
        Self
    }
}

impl ModelFactory for DefaultModelFactory {
    fn create(&self, config: ModelConfig) -> Result<Box<dyn Model>> {
        match config.protocol.as_str() {
            "openai-compatible" | "openai-chat-completions" => {
                Ok(Box::new(OpenAiCompatibleModel::new(config)))
            }
            protocol => Err(Error::msg(format!(
                "unsupported model protocol: {protocol}"
            ))),
        }
    }
}

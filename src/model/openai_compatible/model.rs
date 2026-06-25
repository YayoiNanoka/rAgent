use crate::{
    Error, Result,
    model::{LlmRequest, LlmResponse, Model, ModelConfig},
};

use super::{request_json, response_from_json};

#[derive(Debug, Clone)]
pub struct OpenAiCompatibleModel {
    config: ModelConfig,
}

impl OpenAiCompatibleModel {
    pub fn new(config: ModelConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &ModelConfig {
        &self.config
    }

    pub fn name(&self) -> &str {
        &self.config.model
    }
}

impl Model for OpenAiCompatibleModel {
    fn name(&self) -> &str {
        self.name()
    }

    fn generate(&self, request: LlmRequest) -> Result<LlmResponse> {
        let base_url = self
            .config
            .base_url
            .as_ref()
            .ok_or_else(|| Error::msg("missing OpenAI-compatible base_url"))?;
        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let body = request_json(&request);
        let body_text = body.to_string();
        let mut http_request = ureq::post(&url).set("Content-Type", "application/json");

        if let Some(api_key_env) = &self.config.api_key_env {
            let api_key = std::env::var(api_key_env)
                .map_err(|_| Error::msg(format!("missing API key env var: {api_key_env}")))?;
            http_request = http_request.set("Authorization", &format!("Bearer {api_key}"));
        }

        let response = http_request
            .send_string(&body_text)
            .map_err(openai_http_error)?;
        let response_text = response.into_string().map_err(|err| {
            Error::msg(format!("failed to read OpenAI-compatible response: {err}"))
        })?;
        let response_json = serde_json::from_str(&response_text)
            .map_err(|err| Error::msg(format!("invalid OpenAI-compatible response JSON: {err}")))?;

        response_from_json(&response_json)
    }
}

fn openai_http_error(err: ureq::Error) -> Error {
    match err {
        ureq::Error::Status(status, response) => {
            let body = response.into_string().unwrap_or_default();
            Error::msg(format!(
                "OpenAI-compatible request failed with status {status}: {body}"
            ))
        }
        ureq::Error::Transport(transport) => Error::msg(format!(
            "OpenAI-compatible request transport error: {transport}"
        )),
    }
}

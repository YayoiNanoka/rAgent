use crate::{
    Error, Result,
    model::{AsyncLlmResponseStream, LlmRequest, LlmResponse, Model, ModelConfig},
};

use super::{
    request_json, response_from_json, streaming::OpenAiStreamingAggregator, streaming_request_json,
};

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

    fn generate_async_stream(&self, request: LlmRequest) -> AsyncLlmResponseStream<'_> {
        let config = self.config.clone();

        Box::pin(async_stream::try_stream! {
            let base_url = config
                .base_url
                .as_ref()
                .ok_or_else(|| Error::msg("missing OpenAI-compatible base_url"))?;
            let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
            let mut builder = reqwest::Client::new()
                .post(url)
                .json(&streaming_request_json(&request));

            if let Some(api_key_env) = &config.api_key_env {
                let api_key = std::env::var(api_key_env)
                    .map_err(|_| Error::msg(format!("missing API key env var: {api_key_env}")))?;
                builder = builder.bearer_auth(api_key);
            }

            let response = builder
                .send()
                .await
                .map_err(|err| Error::msg(format!("OpenAI-compatible streaming request failed: {err}")))?;

            let response = if !response.status().is_success() {
                let status = response.status();
                let body = response.text().await.unwrap_or_default();
                Err(Error::msg(format!(
                    "OpenAI-compatible streaming request failed with status {status}: {body}"
                )))
            } else {
                Ok(response)
            }?;

            let mut aggregator = OpenAiStreamingAggregator::new();
            let mut buffer = String::new();
            let mut chunks = response.bytes_stream();

            while let Some(chunk) = futures_util::StreamExt::next(&mut chunks).await {
                let chunk = chunk.map_err(|err| {
                    Error::msg(format!("failed to read OpenAI-compatible stream chunk: {err}"))
                })?;
                buffer.push_str(&String::from_utf8_lossy(&chunk));

                while let Some((frame_end, delimiter_len)) = next_sse_frame(&buffer) {
                    let frame = buffer[..frame_end].to_string();
                    buffer = buffer[frame_end + delimiter_len..].to_string();

                    for response in process_sse_frame(&mut aggregator, &frame)? {
                        yield response;
                    }
                }
            }

            if !buffer.trim().is_empty() {
                for response in process_sse_frame(&mut aggregator, &buffer)? {
                    yield response;
                }
            }

            if let Some(final_response) = aggregator.finish()? {
                yield final_response;
            }
        })
    }
}

fn process_sse_frame(
    aggregator: &mut OpenAiStreamingAggregator,
    frame: &str,
) -> Result<Vec<LlmResponse>> {
    let mut responses = Vec::new();

    for line in frame.lines() {
        let Some(data) = line.trim().strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" || data.is_empty() {
            continue;
        }
        responses.extend(aggregator.process_data(data)?);
    }

    Ok(responses)
}

fn next_sse_frame(buffer: &str) -> Option<(usize, usize)> {
    match (buffer.find("\n\n"), buffer.find("\r\n\r\n")) {
        (Some(lf), Some(crlf)) if crlf < lf => Some((crlf, 4)),
        (Some(lf), _) => Some((lf, 2)),
        (None, Some(crlf)) => Some((crlf, 4)),
        (None, None) => None,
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

#[cfg(test)]
mod tests {
    use super::next_sse_frame;

    #[test]
    fn finds_lf_and_crlf_sse_frame_delimiters() {
        assert_eq!(next_sse_frame("data: {}\n\n"), Some((8, 2)));
        assert_eq!(next_sse_frame("data: {}\r\n\r\n"), Some((8, 4)));
    }
}

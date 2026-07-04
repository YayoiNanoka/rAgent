use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    Error, Result,
    content::{Content, Part, Role, ToolCall},
    model::LlmResponse,
};

#[derive(Debug, Default)]
pub struct OpenAiStreamingAggregator {
    text_buffer: String,
    tool_calls: BTreeMap<usize, ToolCallAccumulator>,
}

#[derive(Debug, Default)]
struct ToolCallAccumulator {
    id: Option<String>,
    name: Option<String>,
    arguments: String,
}

impl OpenAiStreamingAggregator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn process_data(&mut self, data: &str) -> Result<Vec<LlmResponse>> {
        if data.trim() == "[DONE]" {
            return Ok(vec![]);
        }

        let value: Value = serde_json::from_str(data)
            .map_err(|err| Error::msg(format!("invalid OpenAI-compatible stream JSON: {err}")))?;
        let mut responses = Vec::new();

        if let Some(choices) = value.get("choices").and_then(Value::as_array) {
            for choice in choices {
                let Some(delta) = choice.get("delta") else {
                    continue;
                };

                if let Some(content) = delta.get("content").and_then(Value::as_str) {
                    if !content.is_empty() {
                        self.text_buffer.push_str(content);
                        responses.push(LlmResponse {
                            content: Some(Content {
                                role: Role::Model,
                                parts: vec![Part::Text(content.to_string())],
                            }),
                            partial: true,
                            usage: None,
                            metadata: None,
                        });
                    }
                }

                if let Some(tool_calls) = delta.get("tool_calls").and_then(Value::as_array) {
                    for tool_call in tool_calls {
                        let index =
                            tool_call.get("index").and_then(Value::as_u64).unwrap_or(0) as usize;
                        let entry = self.tool_calls.entry(index).or_default();

                        if let Some(id) = tool_call.get("id").and_then(Value::as_str) {
                            entry.id = Some(id.to_string());
                        }

                        if let Some(function) = tool_call.get("function") {
                            if let Some(name) = function.get("name").and_then(Value::as_str) {
                                entry.name = Some(name.to_string());
                            }

                            if let Some(arguments) =
                                function.get("arguments").and_then(Value::as_str)
                            {
                                entry.arguments.push_str(arguments);
                            }
                        }
                    }
                }
            }
        }

        Ok(responses)
    }

    pub fn finish(self) -> Result<Option<LlmResponse>> {
        let mut parts = Vec::new();

        if !self.text_buffer.is_empty() {
            parts.push(Part::Text(self.text_buffer));
        }

        for (_, tool_call) in self.tool_calls {
            let id = tool_call.id.unwrap_or_else(|| "tool-call".to_string());
            let name = tool_call
                .name
                .ok_or_else(|| Error::msg("missing streamed tool call name"))?;
            let args = if tool_call.arguments.trim().is_empty() {
                Value::Object(Default::default())
            } else {
                serde_json::from_str(&tool_call.arguments).map_err(|err| {
                    Error::msg(format!("invalid streamed tool call arguments: {err}"))
                })?
            };

            parts.push(Part::ToolCall(ToolCall { id, name, args }));
        }

        if parts.is_empty() {
            return Ok(None);
        }

        Ok(Some(LlmResponse {
            content: Some(Content {
                role: Role::Model,
                parts,
            }),
            partial: false,
            usage: None,
            metadata: None,
        }))
    }
}

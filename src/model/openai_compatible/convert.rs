use serde_json::{Value, json};

use crate::{
    Error, Result,
    content::{Content, Part, Role, ToolCall},
    model::{LlmRequest, LlmResponse, LlmResponseMetadata, ModelUsage},
};

pub fn request_json(request: &LlmRequest) -> Value {
    let mut messages = Vec::new();

    if let Some(system_prompt) = &request.system_prompt {
        messages.push(json!({
            "role": "system",
            "content": system_prompt,
        }));
    }

    for content in &request.contents {
        messages.extend(content_messages(content));
    }

    let mut body = json!({
        "model": request.model,
        "messages": messages,
    });

    if !request.tools.is_empty() {
        body["tools"] = Value::Array(
            request
                .tools
                .iter()
                .map(|tool| {
                    json!({
                        "type": "function",
                        "function": {
                            "name": tool.name,
                            "description": tool.description,
                            "parameters": tool.input_schema.clone().unwrap_or_else(default_schema),
                        }
                    })
                })
                .collect(),
        );
    }

    if let Some(output_schema) = &request.output_schema {
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": {
                "name": "model_response",
                "schema": output_schema,
                "strict": true,
            }
        });
    }

    if let Some(config) = &request.generate_content_config {
        if let Some(temperature) = config.temperature {
            body["temperature"] = json!(temperature);
        }
        if let Some(top_p) = config.top_p {
            body["top_p"] = json!(top_p);
        }
        if let Some(max_output_tokens) = config.max_output_tokens {
            body["max_tokens"] = json!(max_output_tokens);
        }
        if !config.stop_sequences.is_empty() {
            body["stop"] = json!(config.stop_sequences);
        }
    }

    body
}

pub fn streaming_request_json(request: &LlmRequest) -> Value {
    let mut body = request_json(request);
    if let Some(object) = body.as_object_mut() {
        object.insert("stream".to_string(), Value::Bool(true));
    }
    body
}

pub fn response_from_json(value: &Value) -> Result<LlmResponse> {
    let message = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .ok_or_else(|| Error::msg("missing OpenAI-compatible response message"))?;

    let mut parts = Vec::new();

    if let Some(text) = message.get("content").and_then(Value::as_str) {
        if !text.is_empty() {
            parts.push(Part::Text(text.to_string()));
        }
    }

    if let Some(tool_calls) = message.get("tool_calls").and_then(Value::as_array) {
        for tool_call in tool_calls {
            parts.push(Part::ToolCall(parse_tool_call(tool_call)?));
        }
    }

    Ok(LlmResponse {
        content: if parts.is_empty() {
            None
        } else {
            Some(Content {
                role: Role::Model,
                parts,
            })
        },
        partial: false,
        usage: usage_from_json(value),
        metadata: metadata_from_json(value),
    })
}

fn metadata_from_json(value: &Value) -> Option<LlmResponseMetadata> {
    let finish_reason = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("finish_reason"))
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let model_version = value
        .get("model")
        .and_then(Value::as_str)
        .map(ToString::to_string);

    if finish_reason.is_none() && model_version.is_none() {
        return None;
    }

    Some(LlmResponseMetadata {
        finish_reason,
        model_version,
        error: None,
        citations: Vec::new(),
        grounding_metadata: None,
    })
}

fn usage_from_json(value: &Value) -> Option<ModelUsage> {
    let usage = value.get("usage")?;
    Some(ModelUsage {
        prompt_tokens: usage
            .get("prompt_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        completion_tokens: usage
            .get("completion_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
        total_tokens: usage
            .get("total_tokens")
            .and_then(Value::as_u64)
            .unwrap_or_default(),
    })
}

fn content_messages(content: &Content) -> Vec<Value> {
    match content.role {
        Role::User => vec![json!({
            "role": "user",
            "content": text_from_parts(&content.parts),
        })],
        Role::Model => model_messages(&content.parts),
        Role::Tool => tool_messages(&content.parts),
    }
}

fn model_messages(parts: &[Part]) -> Vec<Value> {
    let text = text_from_parts(parts);
    let tool_calls = parts
        .iter()
        .filter_map(|part| match part {
            Part::ToolCall(tool_call) => Some(json!({
                "id": tool_call.id,
                "type": "function",
                "function": {
                    "name": tool_call.name,
                    "arguments": tool_call.args.to_string(),
                }
            })),
            _ => None,
        })
        .collect::<Vec<_>>();

    if tool_calls.is_empty() {
        vec![json!({
            "role": "assistant",
            "content": text,
        })]
    } else {
        vec![json!({
            "role": "assistant",
            "content": if text.is_empty() { Value::Null } else { Value::String(text) },
            "tool_calls": tool_calls,
        })]
    }
}

fn tool_messages(parts: &[Part]) -> Vec<Value> {
    parts
        .iter()
        .filter_map(|part| match part {
            Part::ToolResponse(response) => Some(json!({
                "role": "tool",
                "tool_call_id": response.call_id,
                "name": response.name,
                "content": response.result.to_string(),
            })),
            _ => None,
        })
        .collect()
}

fn text_from_parts(parts: &[Part]) -> String {
    parts
        .iter()
        .filter_map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn parse_tool_call(value: &Value) -> Result<ToolCall> {
    let function = value
        .get("function")
        .ok_or_else(|| Error::msg("missing tool call function"))?;
    let args_text = function
        .get("arguments")
        .and_then(Value::as_str)
        .unwrap_or("{}");
    let args = serde_json::from_str(args_text)
        .map_err(|err| Error::msg(format!("invalid tool call arguments: {err}")))?;

    Ok(ToolCall {
        id: value
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        name: function
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::msg("missing tool call function name"))?
            .to_string(),
        args,
    })
}

fn default_schema() -> Value {
    json!({
        "type": "object",
        "properties": {},
    })
}

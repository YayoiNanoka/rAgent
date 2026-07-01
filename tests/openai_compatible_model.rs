use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

use serde_json::json;

use r_agent::{
    content::{Content, Part, Role, ToolCall, ToolResponse},
    model::{
        GenerateContentConfig, LlmRequest, Model, ModelConfig, ModelUsage, OpenAiCompatibleModel,
        openai_compatible::{request_json, response_from_json},
    },
    tool::ToolDeclaration,
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

#[test]
fn converts_internal_request_to_openai_compatible_json() {
    let request = LlmRequest {
        model: "test-model".to_string(),
        system_prompt: Some("Use tools when useful.".to_string()),
        contents: vec![
            text_content(Role::User, "weather in Tokyo?"),
            Content {
                role: Role::Model,
                parts: vec![Part::ToolCall(ToolCall {
                    id: "call-1".to_string(),
                    name: "get_weather".to_string(),
                    args: json!({ "city": "Tokyo" }),
                })],
            },
            Content {
                role: Role::Tool,
                parts: vec![Part::ToolResponse(ToolResponse {
                    call_id: "call-1".to_string(),
                    name: "get_weather".to_string(),
                    result: json!({ "forecast": "sunny" }),
                })],
            },
        ],
        tools: vec![ToolDeclaration {
            name: "get_weather".to_string(),
            description: "Gets weather.".to_string(),
            input_schema: Some(json!({
                "type": "object",
                "properties": {
                    "city": { "type": "string" }
                },
                "required": ["city"]
            })),
            output_schema: None,
        }],
        generate_content_config: None,
        output_schema: None,
    };

    let actual = request_json(&request);

    assert_eq!(
        actual,
        json!({
            "model": "test-model",
            "messages": [
                { "role": "system", "content": "Use tools when useful." },
                { "role": "user", "content": "weather in Tokyo?" },
                {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [
                        {
                            "id": "call-1",
                            "type": "function",
                            "function": {
                                "name": "get_weather",
                                "arguments": "{\"city\":\"Tokyo\"}"
                            }
                        }
                    ]
                },
                {
                    "role": "tool",
                    "tool_call_id": "call-1",
                    "name": "get_weather",
                    "content": "{\"forecast\":\"sunny\"}"
                }
            ],
            "tools": [
                {
                    "type": "function",
                    "function": {
                        "name": "get_weather",
                        "description": "Gets weather.",
                        "parameters": {
                            "type": "object",
                            "properties": {
                                "city": { "type": "string" }
                            },
                            "required": ["city"]
                        }
                    }
                }
            ]
        })
    );
}

#[test]
fn request_json_includes_generate_content_config() {
    let request = LlmRequest {
        model: "test-model".to_string(),
        system_prompt: None,
        contents: vec![text_content(Role::User, "hello")],
        tools: Vec::new(),
        generate_content_config: Some(GenerateContentConfig {
            temperature: Some(0.2),
            top_p: Some(0.9),
            max_output_tokens: Some(1024),
            stop_sequences: vec!["END".to_string()],
        }),
        output_schema: None,
    };

    let actual = request_json(&request);

    assert_eq!(actual["temperature"], json!(0.2));
    assert_eq!(actual["top_p"], json!(0.9));
    assert_eq!(actual["max_tokens"], json!(1024));
    assert_eq!(actual["stop"], json!(["END"]));
}

#[test]
fn request_json_includes_output_schema_response_format() {
    let schema = json!({
        "type": "object",
        "properties": {
            "answer": { "type": "string" }
        },
        "required": ["answer"]
    });
    let request = LlmRequest {
        model: "test-model".to_string(),
        system_prompt: None,
        contents: vec![text_content(Role::User, "hello")],
        tools: Vec::new(),
        generate_content_config: None,
        output_schema: Some(schema.clone()),
    };

    let actual = request_json(&request);

    assert_eq!(
        actual["response_format"],
        json!({
            "type": "json_schema",
            "json_schema": {
                "name": "model_response",
                "schema": schema,
                "strict": true
            }
        })
    );
}

#[test]
fn converts_openai_compatible_text_response_to_llm_response() {
    let response = response_from_json(&json!({
        "choices": [
            {
                "message": {
                    "role": "assistant",
                    "content": "It is sunny."
                }
            }
        ],
        "usage": {
            "prompt_tokens": 7,
            "completion_tokens": 3,
            "total_tokens": 10
        }
    }))
    .unwrap();

    assert_eq!(
        response.content,
        Some(text_content(Role::Model, "It is sunny."))
    );
    assert!(!response.partial);
    assert_eq!(
        response.usage,
        Some(ModelUsage {
            prompt_tokens: 7,
            completion_tokens: 3,
            total_tokens: 10,
        })
    );
}

#[test]
fn converts_openai_compatible_text_response_without_usage_to_llm_response() {
    let response = response_from_json(&json!({
        "choices": [
            {
                "message": {
                    "role": "assistant",
                    "content": "It is sunny."
                }
            }
        ]
    }))
    .unwrap();

    assert_eq!(
        response.content,
        Some(text_content(Role::Model, "It is sunny."))
    );
    assert!(!response.partial);
    assert_eq!(response.usage, None);
}

#[test]
fn converts_openai_compatible_tool_call_response_to_llm_response() {
    let response = response_from_json(&json!({
        "choices": [
            {
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [
                        {
                            "id": "call-1",
                            "type": "function",
                            "function": {
                                "name": "get_weather",
                                "arguments": "{\"city\":\"Tokyo\"}"
                            }
                        }
                    ]
                }
            }
        ]
    }))
    .unwrap();

    assert_eq!(
        response.content,
        Some(Content {
            role: Role::Model,
            parts: vec![Part::ToolCall(ToolCall {
                id: "call-1".to_string(),
                name: "get_weather".to_string(),
                args: json!({ "city": "Tokyo" }),
            })],
        })
    );
    assert!(!response.partial);
}

#[test]
fn creates_model_from_openai_compatible_config() {
    let model = OpenAiCompatibleModel::new(ModelConfig {
        provider: "local".to_string(),
        protocol: "openai-compatible".to_string(),
        model: "test-model".to_string(),
        base_url: Some("http://localhost:11434/v1".to_string()),
        api_key_env: Some("TEST_API_KEY".to_string()),
    });

    assert_eq!(model.name(), "test-model");
}

#[test]
#[ignore = "requires permission to bind a local TCP listener"]
fn generate_posts_chat_completion_request_and_parses_response() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buffer = [0_u8; 4096];
        let bytes_read = stream.read(&mut buffer).unwrap();
        let request = String::from_utf8_lossy(&buffer[..bytes_read]);
        assert!(request.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(request.contains("\"model\":\"test-model\""));
        assert!(request.contains("\"content\":\"hello\""));

        let body = json!({
            "choices": [
                {
                    "message": {
                        "role": "assistant",
                        "content": "hello back"
                    }
                }
            ]
        })
        .to_string();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
            body.len(),
            body
        );
        stream.write_all(response.as_bytes()).unwrap();
    });
    let model = OpenAiCompatibleModel::new(ModelConfig {
        provider: "local".to_string(),
        protocol: "openai-compatible".to_string(),
        model: "test-model".to_string(),
        base_url: Some(format!("http://{addr}/v1")),
        api_key_env: None,
    });

    let response = model
        .generate(LlmRequest {
            model: "test-model".to_string(),
            system_prompt: None,
            contents: vec![text_content(Role::User, "hello")],
            tools: Vec::new(),
            generate_content_config: None,
            output_schema: None,
        })
        .unwrap();

    assert_eq!(
        response.content,
        Some(text_content(Role::Model, "hello back"))
    );
    server.join().unwrap();
}

#[test]
fn generate_errors_when_api_key_env_is_missing() {
    let model = OpenAiCompatibleModel::new(ModelConfig {
        provider: "local".to_string(),
        protocol: "openai-compatible".to_string(),
        model: "test-model".to_string(),
        base_url: Some("http://127.0.0.1:1/v1".to_string()),
        api_key_env: Some("R_AGENT_MISSING_TEST_API_KEY".to_string()),
    });

    let err = model
        .generate(LlmRequest {
            model: "test-model".to_string(),
            system_prompt: None,
            contents: vec![text_content(Role::User, "hello")],
            tools: Vec::new(),
            generate_content_config: None,
            output_schema: None,
        })
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        "missing API key env var: R_AGENT_MISSING_TEST_API_KEY"
    );
}

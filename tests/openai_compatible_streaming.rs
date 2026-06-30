use r_agent::{content::Part, model::openai_compatible::streaming::OpenAiStreamingAggregator};

#[test]
fn aggregator_emits_partial_text_and_final_text() {
    let mut aggregator = OpenAiStreamingAggregator::new();
    let partial = aggregator
        .process_data(r#"{"choices":[{"delta":{"content":"hel"}}]}"#)
        .unwrap();

    assert_eq!(partial.len(), 1);
    assert!(partial[0].partial);

    let final_response = aggregator.finish().unwrap().unwrap();
    assert!(!final_response.partial);
    let content = final_response.content.unwrap();
    assert_eq!(content.parts, vec![Part::Text("hel".to_string())]);
}

#[test]
fn aggregator_collects_tool_call_arguments() {
    let mut aggregator = OpenAiStreamingAggregator::new();
    aggregator
        .process_data(
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-1","function":{"name":"get_weather","arguments":"{\"city\""}}]}}]}"#,
        )
        .unwrap();
    aggregator
        .process_data(
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":":\"Tokyo\"}"}}]}}]}"#,
        )
        .unwrap();

    let final_response = aggregator.finish().unwrap().unwrap();
    let content = final_response.content.unwrap();
    match &content.parts[0] {
        Part::ToolCall(call) => {
            assert_eq!(call.id, "call-1");
            assert_eq!(call.name, "get_weather");
            assert_eq!(call.args["city"], "Tokyo");
        }
        other => panic!("expected tool call, got {other:?}"),
    }
}

#[test]
fn aggregator_errors_on_invalid_tool_call_arguments() {
    let mut aggregator = OpenAiStreamingAggregator::new();
    aggregator
        .process_data(
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call-1","function":{"name":"get_weather","arguments":"{\"city\""}}]}}]}"#,
        )
        .unwrap();

    let err = aggregator.finish().unwrap_err();
    assert!(
        err.to_string()
            .contains("invalid streamed tool call arguments")
    );
}

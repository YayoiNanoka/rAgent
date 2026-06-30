use serde_json::{Value, json};

use r_agent::{
    Result,
    artifact::ArtifactFacade,
    memory::MemoryFacade,
    session::Session,
    tool::{FunctionTool, Tool, ToolContext},
};

fn context() -> ToolContext {
    ToolContext {
        invocation_id: "invocation-1".to_string(),
        tool_call_id: Some("call-1".to_string()),
        session_snapshot: Session::new("demo_app", "user-1", "session-1"),
        actions: Default::default(),
        confirmation: None,
        artifacts: ArtifactFacade::new_in_memory("demo_app", "user-1", "session-1"),
        memory: MemoryFacade::new_in_memory("demo_app", "user-1"),
    }
}

fn weather_input_schema() -> Value {
    json!({
        "type": "object",
        "required": ["city"],
        "properties": {
            "city": { "type": "string" }
        }
    })
}

#[test]
fn function_tool_runs_with_valid_args() {
    let tool = FunctionTool::new("get_weather", "Gets weather for a city.", |_, args| {
        Ok(json!({
            "forecast": "sunny",
            "city": args["city"],
        }))
    })
    .with_input_schema(weather_input_schema());
    let mut ctx = context();

    let result = tool.run(&mut ctx, json!({ "city": "Tokyo" })).unwrap();

    assert_eq!(result, json!({ "forecast": "sunny", "city": "Tokyo" }));
}

#[test]
fn function_tool_errors_when_required_argument_is_missing() {
    let tool = FunctionTool::new("get_weather", "Gets weather for a city.", |_, _| {
        Ok(json!({ "forecast": "sunny" }))
    })
    .with_input_schema(weather_input_schema());
    let mut ctx = context();

    let err = tool.run(&mut ctx, json!({})).unwrap_err();

    assert_eq!(
        err.to_string(),
        "tool argument validation failed: missing required field `city`"
    );
}

#[test]
fn function_tool_wraps_non_object_result() {
    let tool = FunctionTool::new("get_weather", "Gets weather for a city.", |_, _| {
        Ok(json!("sunny"))
    });
    let mut ctx = context();

    let result = tool.run(&mut ctx, json!({})).unwrap();

    assert_eq!(result, json!({ "result": "sunny" }));
}

#[test]
fn function_tool_exposes_static_schemas() {
    let input_schema = weather_input_schema();
    let output_schema = json!({
        "type": "object",
        "properties": {
            "forecast": { "type": "string" }
        }
    });
    let tool = FunctionTool::new("get_weather", "Gets weather for a city.", |_, _| {
        Ok(json!({ "forecast": "sunny" }))
    })
    .with_input_schema(input_schema.clone())
    .with_output_schema(output_schema.clone());

    assert_eq!(tool.input_schema(), Some(&input_schema));
    assert_eq!(tool.output_schema(), Some(&output_schema));
}

#[test]
fn function_tool_can_be_marked_long_running() {
    let tool = FunctionTool::new("run_job", "Runs a long job.", |_, _| {
        Ok(json!({ "status": "pending" }))
    })
    .with_long_running();

    assert!(tool.is_long_running());
}

#[test]
fn function_tool_converts_panic_to_result_error() {
    let tool = FunctionTool::new("panic_tool", "Panics.", |_, _| -> Result<Value> {
        panic!("boom")
    });
    let mut ctx = context();

    let err = tool.run(&mut ctx, json!({})).unwrap_err();

    assert_eq!(err.to_string(), "tool panicked: boom");
}

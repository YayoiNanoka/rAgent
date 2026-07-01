use serde_json::{Value, json};

use crate::{Error, Result};

pub(crate) fn validate_input_schema(schema: Option<&Value>, args: &Value) -> Result<()> {
    validate_json_schema(schema, args, "tool argument")
}

pub(crate) fn validate_output_schema(schema: Option<&Value>, output: &Value) -> Result<()> {
    validate_json_schema(schema, output, "model output")
}

pub(crate) fn validate_json_schema(
    schema: Option<&Value>,
    value: &Value,
    label: &str,
) -> Result<()> {
    let Some(schema) = schema else {
        return Ok(());
    };

    let required = schema
        .get("required")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let expects_object =
        schema.get("type").and_then(Value::as_str) == Some("object") || !required.is_empty();
    if expects_object && !value.is_object() {
        return Err(Error::msg(format!(
            "{label} validation failed: expected object"
        )));
    }

    let Some(value_object) = value.as_object() else {
        return Ok(());
    };

    for field in required.iter().filter_map(Value::as_str) {
        if !value_object.contains_key(field) {
            return Err(Error::msg(format!(
                "{label} validation failed: missing required field `{field}`"
            )));
        }
    }

    Ok(())
}

pub(crate) fn normalize_tool_result(result: Value) -> Value {
    if result.is_object() {
        result
    } else {
        json!({ "result": result })
    }
}

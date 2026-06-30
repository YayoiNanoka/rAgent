use serde_json::{Value, json};

use crate::{Error, Result};

pub(crate) fn validate_input_schema(schema: Option<&Value>, args: &Value) -> Result<()> {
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
    if expects_object && !args.is_object() {
        return Err(Error::msg(
            "tool argument validation failed: expected object arguments",
        ));
    }

    let Some(args_object) = args.as_object() else {
        return Ok(());
    };

    for field in required.iter().filter_map(Value::as_str) {
        if !args_object.contains_key(field) {
            return Err(Error::msg(format!(
                "tool argument validation failed: missing required field `{field}`"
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

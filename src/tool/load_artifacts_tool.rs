use serde_json::{Value, json};

use crate::{Error, Result, artifact::Artifact, model::LlmRequest};

use super::{Tool, ToolContext};

pub const LOAD_ARTIFACTS_TOOL_NAME: &str = "load_artifacts";

pub struct LoadArtifactsTool;

impl LoadArtifactsTool {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LoadArtifactsTool {
    fn default() -> Self {
        Self::new()
    }
}

impl Tool for LoadArtifactsTool {
    fn name(&self) -> &str {
        LOAD_ARTIFACTS_TOOL_NAME
    }

    fn description(&self) -> &str {
        "Loads one or more artifacts from the current session."
    }

    fn input_schema(&self) -> Option<&Value> {
        None
    }

    fn process_request(&self, ctx: &mut ToolContext, request: &mut LlmRequest) -> Result<()> {
        let artifacts = ctx.artifacts.list()?.names;
        if artifacts.is_empty() {
            return Ok(());
        }

        append_system_prompt(
            request,
            &format!(
                "Artifacts are available in the current session. Use the load_artifacts tool \
with artifact names when you need their contents.\nAvailable artifacts:\n{}",
                artifacts
                    .iter()
                    .map(|name| format!("- {name}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        );
        Ok(())
    }

    fn run(&self, ctx: &mut ToolContext, args: Value) -> Result<Value> {
        let names = args
            .get("names")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::msg("missing required parameter: names"))?;
        let mut artifacts = Vec::with_capacity(names.len());

        for name in names {
            let name = name
                .as_str()
                .ok_or_else(|| Error::msg("artifact names must be strings"))?;
            let artifact = ctx.load_artifact(name)?;
            artifacts.push(artifact_json(name, artifact));
        }

        Ok(json!({ "artifacts": artifacts }))
    }
}

fn append_system_prompt(request: &mut LlmRequest, instruction: &str) {
    match &mut request.system_prompt {
        Some(prompt) if !prompt.is_empty() => {
            prompt.push_str("\n\n");
            prompt.push_str(instruction);
        }
        _ => request.system_prompt = Some(instruction.to_string()),
    }
}

fn artifact_json(name: &str, artifact: Artifact) -> Value {
    let text = String::from_utf8(artifact.data.clone()).ok();
    json!({
        "name": name,
        "mime_type": artifact.mime_type,
        "text": text,
        "data": artifact.data,
    })
}

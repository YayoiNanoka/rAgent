use std::sync::Arc;
use std::time::SystemTime;

use serde_json::{Value, json};

use r_agent::{
    Result,
    content::{Content, Part, Role, ToolCall},
    event::{Event, EventActions},
    llm_agent::{IncludeContents, LlmAgent, LlmAgentCallbacks, LlmAgentConfig},
    model::{FakeModel, LlmResponse},
    runner::Runner,
    session::{InMemorySessionService, SessionService},
    tool::{
        FunctionTool, StaticToolset, Tool, ToolContext, Toolset, ToolsetContext,
        allowed_tools_predicate, filter_toolset,
    },
};

fn text_content(role: Role, text: &str) -> Content {
    Content {
        role,
        parts: vec![Part::Text(text.to_string())],
    }
}

fn tool_call_content(name: &str) -> Content {
    Content {
        role: Role::Model,
        parts: vec![Part::ToolCall(ToolCall {
            id: "call-1".to_string(),
            name: name.to_string(),
            args: json!({}),
        })],
    }
}

fn named_tool(name: &str) -> Arc<dyn Tool> {
    Arc::new(FunctionTool::new(
        name,
        format!("Runs {name}."),
        |_ctx: &mut ToolContext, _args: Value| Ok(json!({ "ok": true })),
    ))
}

struct StateToolset {
    required_key: String,
    tool: Arc<dyn Tool>,
}

impl Toolset for StateToolset {
    fn name(&self) -> &str {
        "state_toolset"
    }

    fn tools(&self, ctx: &ToolsetContext) -> Result<Vec<Arc<dyn Tool>>> {
        if ctx.session_snapshot.state.contains_key(&self.required_key) {
            Ok(vec![self.tool.clone()])
        } else {
            Ok(Vec::new())
        }
    }
}

#[test]
fn dynamic_toolset_exposes_tools_from_current_session_state() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(text_content(Role::Model, "done")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let model_handle = model.clone();
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "Assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: vec![Arc::new(StateToolset {
            required_key: "project_id".to_string(),
            tool: named_tool("project_search"),
        })],
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 2,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let session_service = InMemorySessionService::new();
    session_service
        .create("app", "user-1", "session-1")
        .unwrap();
    let mut actions = EventActions::default();
    actions
        .state_delta
        .insert("project_id".to_string(), json!("p1"));
    session_service
        .append_event(
            "app",
            "user-1",
            "session-1",
            Event {
                id: "state-event".to_string(),
                invocation_id: "setup".to_string(),
                branch: None,
                author: "setup".to_string(),
                timestamp: SystemTime::now(),
                content: None,
                actions,
                partial: false,
            },
        )
        .unwrap();
    let runner = Runner::new("app", Box::new(agent), session_service, true);

    runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "search project"),
        )
        .unwrap();

    let requests = model_handle.requests();
    assert_eq!(requests[0].tools.len(), 1);
    assert_eq!(requests[0].tools[0].name, "project_search");
}

#[test]
fn filter_toolset_uses_predicate_to_limit_visible_tools() {
    let source = Arc::new(StaticToolset::new(
        "all_tools",
        vec![named_tool("read_file"), named_tool("write_file")],
    ));
    let filtered = filter_toolset(source, allowed_tools_predicate(["read_file"]));
    let ctx = ToolsetContext::for_test();

    let tools = filtered.tools(&ctx).unwrap();

    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name(), "read_file");
}

#[test]
fn llm_agent_rejects_tool_call_that_was_not_visible_to_model() {
    let model = FakeModel::new(
        "fake-model",
        LlmResponse {
            content: Some(tool_call_content("hidden_tool")),
            partial: false,
            usage: None,
            metadata: None,
        },
    );
    let agent = LlmAgent::new(LlmAgentConfig {
        name: "assistant".to_string(),
        description: "Assistant.".to_string(),
        global_instruction: None,
        system_prompt: String::new(),
        instruction_provider: None,
        model: Box::new(model),
        generate_content_config: None,
        tools: Vec::new(),
        toolsets: Vec::new(),
        sub_agents: Vec::new(),
        transfer_policy: Default::default(),
        max_steps: 2,
        include_contents: IncludeContents::Default,
        callbacks: LlmAgentCallbacks::default(),
        input_schema: None,
        output_schema: None,
        output_key: None,
    });
    let runner = Runner::new("app", Box::new(agent), InMemorySessionService::new(), true);

    let err = runner
        .run(
            "user-1",
            "session-1",
            text_content(Role::User, "call hidden tool"),
        )
        .unwrap_err();

    assert_eq!(
        err.to_string(),
        "tool not visible in current invocation: hidden_tool"
    );
}

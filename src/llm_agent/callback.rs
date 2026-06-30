use serde_json::Value;

use crate::{
    Result,
    agent::InvocationContext,
    content::{Content, ToolCall},
    error::Error,
    model::{LlmRequest, LlmResponse},
    tool::ToolContext,
};

pub type BeforeAgentCallback =
    Box<dyn Fn(&InvocationContext) -> Result<Option<Content>> + Send + Sync>;
pub type AfterAgentCallback = Box<
    dyn Fn(&InvocationContext, &[crate::event::Event]) -> Result<Option<Content>> + Send + Sync,
>;

pub type BeforeModelCallback =
    Box<dyn Fn(&InvocationContext, &mut LlmRequest) -> Result<Option<LlmResponse>> + Send + Sync>;
pub type AfterModelCallback = Box<
    dyn Fn(&InvocationContext, &LlmRequest, &mut LlmResponse) -> Result<Option<LlmResponse>>
        + Send
        + Sync,
>;
pub type OnModelErrorCallback = Box<
    dyn Fn(&InvocationContext, &LlmRequest, &Error) -> Result<Option<LlmResponse>> + Send + Sync,
>;

pub type BeforeToolCallback =
    Box<dyn Fn(&mut ToolContext, &ToolCall) -> Result<Option<Value>> + Send + Sync>;
pub type AfterToolCallback =
    Box<dyn Fn(&mut ToolContext, &ToolCall, &mut Value) -> Result<Option<Value>> + Send + Sync>;
pub type OnToolErrorCallback =
    Box<dyn Fn(&mut ToolContext, &ToolCall, &Error) -> Result<Option<Value>> + Send + Sync>;

#[derive(Default)]
pub struct LlmAgentCallbacks {
    pub before_agent: Vec<BeforeAgentCallback>,
    pub after_agent: Vec<AfterAgentCallback>,
    pub before_model: Vec<BeforeModelCallback>,
    pub after_model: Vec<AfterModelCallback>,
    pub on_model_error: Vec<OnModelErrorCallback>,
    pub before_tool: Vec<BeforeToolCallback>,
    pub after_tool: Vec<AfterToolCallback>,
    pub on_tool_error: Vec<OnToolErrorCallback>,
}

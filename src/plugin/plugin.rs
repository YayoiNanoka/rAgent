use serde_json::Value;

use crate::{
    Error, Result,
    agent::InvocationContext,
    content::{Content, ToolCall},
    event::Event,
    model::{LlmRequest, LlmResponse},
    tool::ToolContext,
};

pub trait Plugin: Send + Sync {
    fn name(&self) -> &str;

    fn on_user_message(&self, _ctx: &InvocationContext, _content: &mut Content) -> Result<()> {
        Ok(())
    }

    fn before_run(&self, _ctx: &InvocationContext) -> Result<Option<Content>> {
        Ok(None)
    }

    fn after_run(&self, _ctx: &InvocationContext, _events: &[Event]) -> Result<()> {
        Ok(())
    }

    fn on_event(&self, _ctx: &InvocationContext, _event: &mut Event) -> Result<()> {
        Ok(())
    }

    fn before_agent(&self, _ctx: &InvocationContext) -> Result<Option<Content>> {
        Ok(None)
    }

    fn after_agent(&self, _ctx: &InvocationContext, _events: &[Event]) -> Result<Option<Content>> {
        Ok(None)
    }

    fn before_model(
        &self,
        _ctx: &InvocationContext,
        _request: &mut LlmRequest,
    ) -> Result<Option<LlmResponse>> {
        Ok(None)
    }

    fn after_model(
        &self,
        _ctx: &InvocationContext,
        _request: &LlmRequest,
        _response: &mut LlmResponse,
    ) -> Result<Option<LlmResponse>> {
        Ok(None)
    }

    fn on_model_error(
        &self,
        _ctx: &InvocationContext,
        _request: &LlmRequest,
        _error: &Error,
    ) -> Result<Option<LlmResponse>> {
        Ok(None)
    }

    fn before_tool(&self, _ctx: &mut ToolContext, _tool_call: &ToolCall) -> Result<Option<Value>> {
        Ok(None)
    }

    fn after_tool(
        &self,
        _ctx: &mut ToolContext,
        _tool_call: &ToolCall,
        _result: &mut Value,
    ) -> Result<Option<Value>> {
        Ok(None)
    }

    fn on_tool_error(
        &self,
        _ctx: &mut ToolContext,
        _tool_call: &ToolCall,
        _error: &Error,
    ) -> Result<Option<Value>> {
        Ok(None)
    }
}

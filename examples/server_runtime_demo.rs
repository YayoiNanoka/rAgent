use r_agent::{
    Result,
    agent::{CustomAgent, InvocationContext},
    content::{Content, Part, Role},
    event::{Event, EventActions},
    runner::Runner,
    server::{ServerState, router},
    session::InMemorySessionService,
};
use std::time::SystemTime;

#[tokio::main]
async fn main() -> Result<()> {
    let agent = CustomAgent::new("demo_agent", "Returns a fixed demo response.", |ctx| {
        Ok(vec![model_event(&ctx, "hello from r_agent server")])
    });
    let runner = Runner::new(
        "server_demo",
        Box::new(agent),
        InMemorySessionService::new(),
        true,
    );
    let app = router(ServerState::new(runner));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .map_err(|err| r_agent::Error::msg(format!("failed to bind server: {err}")))?;

    println!("server runtime demo listening on http://127.0.0.1:3000");
    axum::serve(listener, app)
        .await
        .map_err(|err| r_agent::Error::msg(format!("server error: {err}")))?;
    Ok(())
}

fn model_event(ctx: &InvocationContext, text: &str) -> Event {
    Event {
        id: format!("{}-demo-response", ctx.invocation_id),
        invocation_id: ctx.invocation_id.clone(),
        branch: None,
        author: ctx.agent_name.clone(),
        timestamp: SystemTime::now(),
        content: Some(Content {
            role: Role::Model,
            parts: vec![Part::Text(text.to_string())],
        }),
        actions: EventActions::default(),
        partial: false,
    }
}

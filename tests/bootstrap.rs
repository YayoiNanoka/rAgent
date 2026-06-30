use r_agent::{Error, Result, agent, content, event, llm_agent, model, runner, session, tool};

#[test]
fn crate_exports_bootstrap_modules_and_result_alias() {
    let _: Result<()> = Ok(());
    let err = Error::msg("bootstrap error");

    assert_eq!(err.to_string(), "bootstrap error");
    assert_eq!(content::MODULE, "content");
    assert_eq!(event::MODULE, "event");
    assert_eq!(session::MODULE, "session");
    assert_eq!(model::MODULE, "model");
    assert_eq!(tool::MODULE, "tool");
    assert_eq!(agent::MODULE, "agent");
    assert_eq!(llm_agent::MODULE, "llm_agent");
    assert_eq!(runner::MODULE, "runner");
}

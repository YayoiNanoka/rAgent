use std::sync::Arc;

use r_agent::{
    agent::{AgentLoader, CustomAgent, MultiAgentLoader, SingleAgentLoader, validate_agent_names},
    runner::Runner,
    session::InMemorySessionService,
};

#[test]
fn single_agent_loader_returns_root_agent() {
    let root = Arc::new(CustomAgent::new("root", "Root agent.", |_| Ok(Vec::new())));
    let loader = SingleAgentLoader::new(root.clone());

    assert_eq!(loader.list_agents().unwrap(), vec!["root".to_string()]);
    assert_eq!(loader.root_agent().unwrap().name(), "root");
    assert_eq!(loader.load_agent("root").unwrap().name(), "root");
}

#[test]
fn multi_agent_loader_loads_agents_by_name() {
    let root = Arc::new(CustomAgent::new("root", "Root agent.", |_| Ok(Vec::new())));
    let helper = Arc::new(CustomAgent::new("helper", "Helper agent.", |_| {
        Ok(Vec::new())
    }));
    let loader = MultiAgentLoader::new(root.clone(), vec![root, helper]).unwrap();

    assert_eq!(
        loader.list_agents().unwrap(),
        vec!["helper".to_string(), "root".to_string()]
    );
    assert_eq!(loader.root_agent().unwrap().name(), "root");
    assert_eq!(loader.load_agent("helper").unwrap().name(), "helper");
}

#[test]
fn duplicate_agent_names_are_rejected() {
    let child_a = CustomAgent::new("child", "Child A.", |_| Ok(Vec::new()));
    let child_b = CustomAgent::new("child", "Child B.", |_| Ok(Vec::new()));
    let root = CustomAgent::new("root", "Root agent.", |_| Ok(Vec::new()))
        .with_sub_agent(Box::new(child_a))
        .with_sub_agent(Box::new(child_b));

    let err = validate_agent_names(&root).unwrap_err();

    assert_eq!(err.to_string(), "duplicate agent name: child");
}

#[test]
fn runner_accepts_arc_agent() {
    let root = Arc::new(CustomAgent::new("root", "Root agent.", |_| Ok(Vec::new())));
    let runner = Runner::new("app", root, InMemorySessionService::new(), true);

    assert_eq!(runner.root_agent.name(), "root");
}

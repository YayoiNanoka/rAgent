use std::{
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use futures_util::StreamExt;

use crate::{
    Error, Result,
    agent::{
        Agent, AsyncEventStream, EventStream, IntoAgentArc, InvocationContext,
        event_stream_from_result, find_agent,
    },
    artifact::{ArtifactFacade, ArtifactService, InMemoryArtifactService},
    content::Content,
    event::{Event, EventActions},
    memory::{InMemoryMemoryService, MemoryFacade, MemoryService},
    plugin::PluginManager,
    session::{Session, SessionService},
    telemetry::{NoopTelemetry, Telemetry, span_attr},
};

use super::RunConfig;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub struct Runner<S: SessionService> {
    pub app_name: String,
    pub root_agent: Arc<dyn Agent>,
    pub session_service: S,
    pub auto_create_session: bool,
    pub artifact_service: Arc<dyn ArtifactService>,
    pub memory_service: Arc<dyn MemoryService>,
    pub plugin_manager: PluginManager,
    pub telemetry: Arc<dyn Telemetry>,
}

impl<S: SessionService> Runner<S> {
    pub fn new(
        app_name: impl Into<String>,
        root_agent: impl IntoAgentArc,
        session_service: S,
        auto_create_session: bool,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent: root_agent.into_agent_arc(),
            session_service,
            auto_create_session,
            artifact_service: Arc::new(InMemoryArtifactService::new()),
            memory_service: Arc::new(InMemoryMemoryService::new()),
            plugin_manager: PluginManager::default(),
            telemetry: Arc::new(NoopTelemetry::new()),
        }
    }

    pub fn with_artifact_service(
        app_name: impl Into<String>,
        root_agent: impl IntoAgentArc,
        session_service: S,
        auto_create_session: bool,
        artifact_service: Arc<dyn ArtifactService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent: root_agent.into_agent_arc(),
            session_service,
            auto_create_session,
            artifact_service,
            memory_service: Arc::new(InMemoryMemoryService::new()),
            plugin_manager: PluginManager::default(),
            telemetry: Arc::new(NoopTelemetry::new()),
        }
    }

    pub fn with_memory_service(
        app_name: impl Into<String>,
        root_agent: impl IntoAgentArc,
        session_service: S,
        auto_create_session: bool,
        memory_service: Arc<dyn MemoryService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent: root_agent.into_agent_arc(),
            session_service,
            auto_create_session,
            artifact_service: Arc::new(InMemoryArtifactService::new()),
            memory_service,
            plugin_manager: PluginManager::default(),
            telemetry: Arc::new(NoopTelemetry::new()),
        }
    }

    pub fn with_plugin_manager(
        app_name: impl Into<String>,
        root_agent: impl IntoAgentArc,
        session_service: S,
        auto_create_session: bool,
        plugin_manager: PluginManager,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent: root_agent.into_agent_arc(),
            session_service,
            auto_create_session,
            artifact_service: Arc::new(InMemoryArtifactService::new()),
            memory_service: Arc::new(InMemoryMemoryService::new()),
            plugin_manager,
            telemetry: Arc::new(NoopTelemetry::new()),
        }
    }

    pub fn with_services(
        app_name: impl Into<String>,
        root_agent: impl IntoAgentArc,
        session_service: S,
        auto_create_session: bool,
        artifact_service: Arc<dyn ArtifactService>,
        memory_service: Arc<dyn MemoryService>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            root_agent: root_agent.into_agent_arc(),
            session_service,
            auto_create_session,
            artifact_service,
            memory_service,
            plugin_manager: PluginManager::default(),
            telemetry: Arc::new(NoopTelemetry::new()),
        }
    }

    pub fn with_telemetry(mut self, telemetry: Arc<dyn Telemetry>) -> Self {
        self.telemetry = telemetry;
        self
    }

    pub fn run(&self, user_id: &str, session_id: &str, user_input: Content) -> Result<Vec<Event>> {
        self.run_with_config(user_id, session_id, user_input, RunConfig::default())
    }

    pub fn run_with_config(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
        config: RunConfig,
    ) -> Result<Vec<Event>> {
        self.run_stream_with_config(user_id, session_id, user_input, config)
            .collect()
    }

    pub fn run_stream(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
    ) -> EventStream<'static> {
        self.run_stream_with_config(user_id, session_id, user_input, RunConfig::default())
    }

    pub fn run_stream_with_config(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
        _config: RunConfig,
    ) -> EventStream<'static> {
        event_stream_from_result(self.run_events(user_id, session_id, user_input))
    }

    pub async fn run_async(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
    ) -> Result<Vec<Event>> {
        self.run_async_stream(user_id, session_id, user_input)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .collect()
    }

    pub fn run_async_stream(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
    ) -> AsyncEventStream<'_> {
        self.run_async_stream_with_config(user_id, session_id, user_input, RunConfig::default())
    }

    pub fn run_async_stream_with_config(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
        _config: RunConfig,
    ) -> AsyncEventStream<'_> {
        let user_id = user_id.to_string();
        let session_id = session_id.to_string();

        Box::pin(async_stream::try_stream! {
            let mut user_input = user_input;
            if self
                .session_service
                .get(&self.app_name, &user_id, &session_id)
                .is_err()
            {
                if self.auto_create_session {
                    self.session_service
                        .create(&self.app_name, &user_id, &session_id)?;
                } else {
                    self.session_service
                        .get(&self.app_name, &user_id, &session_id)?;
                }
            }

            let invocation_id = next_id("invocation");
            let session_snapshot = self
                .session_service
                .get(&self.app_name, &user_id, &session_id)?;
            let agent_name = self.agent_name_to_run(&session_snapshot);
            let mut run_ctx = self.invocation_context(
                &user_id,
                &session_id,
                &invocation_id,
                session_snapshot,
                &agent_name,
                user_input.clone(),
            );

            self.plugin_manager
                .run_on_user_message(&run_ctx, &mut user_input)?;
            run_ctx.user_input = user_input.clone();

            let mut user_event = Event {
                id: next_id("event"),
                invocation_id: invocation_id.clone(),
                branch: None,
                author: "user".to_string(),
                timestamp: SystemTime::now(),
                content: Some(Content {
                    role: user_input.role.clone(),
                    parts: user_input.parts.clone(),
                }),
                actions: EventActions::default(),
                partial: false,
            };

            self.plugin_manager
                .run_on_event(&run_ctx, &mut user_event)?;
            self.session_service.append_event(
                &self.app_name,
                &user_id,
                &session_id,
                user_event.clone(),
            )?;
            let mut events = vec![user_event.clone()];
            yield user_event;

            let session_snapshot = self
                .session_service
                .get(&self.app_name, &user_id, &session_id)?;
            let mut agent_name = self.agent_name_to_run(&session_snapshot);
            run_ctx = self.invocation_context(
                &user_id,
                &session_id,
                &invocation_id,
                session_snapshot,
                &agent_name,
                user_input.clone(),
            );

            if let Some(content) = self.plugin_manager.run_before_run(&run_ctx)? {
                let mut early_event = self.event_from_content(&invocation_id, &agent_name, content);
                self.plugin_manager
                    .run_on_event(&run_ctx, &mut early_event)?;
                self.session_service.append_event(
                    &self.app_name,
                    &user_id,
                    &session_id,
                    early_event.clone(),
                )?;

                events.push(early_event.clone());
                yield early_event;
                self.plugin_manager.run_after_run(&run_ctx, &events)?;
                return;
            }

            loop {
                let session_snapshot = self
                    .session_service
                    .get(&self.app_name, &user_id, &session_id)?;
                let ctx = self.invocation_context(
                    &user_id,
                    &session_id,
                    &invocation_id,
                    session_snapshot,
                    &agent_name,
                    user_input.clone(),
                );

                let agent = find_agent(self.root_agent.as_ref(), &agent_name)
                    .ok_or_else(|| Error::msg(format!("agent not found: {agent_name}")))?;
                let mut stream = agent.run_async_stream(ctx.clone());
                let mut processed_events = Vec::new();

                while let Some(event) = stream.next().await {
                    let mut event = event?;
                    self.plugin_manager.run_on_event(&ctx, &mut event)?;
                    if !event.partial {
                        self.session_service.append_event(
                            &self.app_name,
                            &user_id,
                            &session_id,
                            event.clone(),
                        )?;
                    }
                    processed_events.push(event.clone());
                    events.push(event.clone());
                    yield event;
                }

                let transfer_to_agent = last_transfer_target(&processed_events);
                let Some(next_agent_name) = transfer_to_agent else {
                    break;
                };

                if find_agent(self.root_agent.as_ref(), &next_agent_name).is_none() {
                    Err(Error::msg(format!("agent not found: {next_agent_name}")))?;
                }

                agent_name = next_agent_name;
            }

            self.plugin_manager.run_after_run(&run_ctx, &events)?;
        })
    }

    fn run_events(
        &self,
        user_id: &str,
        session_id: &str,
        user_input: Content,
    ) -> Result<Vec<Event>> {
        let span_id = self.telemetry.start_span(
            "runner.run",
            vec![
                span_attr("app_name", &self.app_name),
                span_attr("user_id", user_id),
                span_attr("session_id", session_id),
            ],
        );
        let result = self.run_events_inner(user_id, session_id, user_input);
        if let Err(err) = &result {
            self.telemetry.record_error(span_id, err);
        }
        self.telemetry.end_span(span_id);
        result
    }

    fn run_events_inner(
        &self,
        user_id: &str,
        session_id: &str,
        mut user_input: Content,
    ) -> Result<Vec<Event>> {
        if self
            .session_service
            .get(&self.app_name, user_id, session_id)
            .is_err()
        {
            if self.auto_create_session {
                self.session_service
                    .create(&self.app_name, user_id, session_id)?;
            } else {
                self.session_service
                    .get(&self.app_name, user_id, session_id)?;
            }
        }

        let invocation_id = next_id("invocation");
        let session_snapshot = self
            .session_service
            .get(&self.app_name, user_id, session_id)?;
        let agent_name = self.agent_name_to_run(&session_snapshot);
        let mut run_ctx = self.invocation_context(
            user_id,
            session_id,
            &invocation_id,
            session_snapshot,
            &agent_name,
            user_input.clone(),
        );

        self.plugin_manager
            .run_on_user_message(&run_ctx, &mut user_input)?;
        run_ctx.user_input = user_input.clone();

        let mut user_event = Event {
            id: next_id("event"),
            invocation_id: invocation_id.clone(),
            branch: None,
            author: "user".to_string(),
            timestamp: SystemTime::now(),
            content: Some(Content {
                role: user_input.role.clone(),
                parts: user_input.parts.clone(),
            }),
            actions: EventActions::default(),
            partial: false,
        };

        self.plugin_manager
            .run_on_event(&run_ctx, &mut user_event)?;
        self.session_service.append_event(
            &self.app_name,
            user_id,
            session_id,
            user_event.clone(),
        )?;

        let session_snapshot = self
            .session_service
            .get(&self.app_name, user_id, session_id)?;
        let mut agent_name = self.agent_name_to_run(&session_snapshot);
        run_ctx = self.invocation_context(
            user_id,
            session_id,
            &invocation_id,
            session_snapshot,
            &agent_name,
            user_input.clone(),
        );
        let mut agent_events = Vec::new();

        if let Some(content) = self.plugin_manager.run_before_run(&run_ctx)? {
            let mut early_event = self.event_from_content(&invocation_id, &agent_name, content);
            self.plugin_manager
                .run_on_event(&run_ctx, &mut early_event)?;
            self.session_service.append_event(
                &self.app_name,
                user_id,
                session_id,
                early_event.clone(),
            )?;

            let events = vec![user_event, early_event];
            self.plugin_manager.run_after_run(&run_ctx, &events)?;
            return Ok(events);
        }

        loop {
            let session_snapshot = self
                .session_service
                .get(&self.app_name, user_id, session_id)?;
            let ctx = self.invocation_context(
                user_id,
                session_id,
                &invocation_id,
                session_snapshot,
                &agent_name,
                user_input.clone(),
            );
            let next_events = {
                let agent = find_agent(self.root_agent.as_ref(), &agent_name)
                    .ok_or_else(|| Error::msg(format!("agent not found: {agent_name}")))?;

                let span_id = self.telemetry.start_span(
                    "agent.run",
                    vec![
                        span_attr("agent_name", agent.name()),
                        span_attr("invocation_id", &invocation_id),
                    ],
                );
                let result = agent.run(ctx.clone());
                if let Err(err) = &result {
                    self.telemetry.record_error(span_id, err);
                }
                self.telemetry.end_span(span_id);
                result?
            };

            let mut processed_events = Vec::with_capacity(next_events.len());
            for mut event in next_events {
                self.plugin_manager.run_on_event(&ctx, &mut event)?;
                if !event.partial {
                    self.session_service.append_event(
                        &self.app_name,
                        user_id,
                        session_id,
                        event.clone(),
                    )?;
                }
                processed_events.push(event);
            }
            let transfer_to_agent = last_transfer_target(&processed_events);
            agent_events.extend(processed_events);

            let Some(next_agent_name) = transfer_to_agent else {
                break;
            };

            if find_agent(self.root_agent.as_ref(), &next_agent_name).is_none() {
                return Err(Error::msg(format!("agent not found: {next_agent_name}")));
            }

            agent_name = next_agent_name;
        }

        let mut events = Vec::with_capacity(agent_events.len() + 1);
        events.push(user_event);
        events.extend(agent_events);
        self.plugin_manager.run_after_run(&run_ctx, &events)?;
        Ok(events)
    }

    fn invocation_context(
        &self,
        user_id: &str,
        session_id: &str,
        invocation_id: &str,
        session_snapshot: Session,
        agent_name: &str,
        user_input: Content,
    ) -> InvocationContext {
        let relationships = agent_relationships(self.root_agent.as_ref(), agent_name);
        InvocationContext {
            app_name: self.app_name.clone(),
            user_id: user_id.to_string(),
            session_id: session_id.to_string(),
            invocation_id: invocation_id.to_string(),
            session_snapshot,
            agent_name: agent_name.to_string(),
            parent_agent_name: relationships
                .as_ref()
                .and_then(|relationship| relationship.parent.clone()),
            peer_agent_names: relationships
                .map(|relationship| relationship.peers)
                .unwrap_or_default(),
            user_input,
            artifacts: ArtifactFacade::new(
                self.app_name.clone(),
                user_id.to_string(),
                session_id.to_string(),
                Arc::clone(&self.artifact_service),
            ),
            memory: MemoryFacade::new(
                self.app_name.clone(),
                user_id.to_string(),
                Arc::clone(&self.memory_service),
            ),
            plugin_manager: self.plugin_manager.clone(),
            telemetry: Arc::clone(&self.telemetry),
        }
    }

    fn event_from_content(&self, invocation_id: &str, author: &str, content: Content) -> Event {
        Event {
            id: next_id("plugin-event"),
            invocation_id: invocation_id.to_string(),
            branch: None,
            author: author.to_string(),
            timestamp: SystemTime::now(),
            content: Some(content),
            actions: EventActions::default(),
            partial: false,
        }
    }

    fn agent_name_to_run(&self, session: &Session) -> String {
        for event in session.events.iter().rev() {
            if let Some(target) = &event.actions.transfer_to_agent {
                if find_agent(self.root_agent.as_ref(), target).is_some() {
                    return target.clone();
                }
            }

            if event.author != "user"
                && find_agent(self.root_agent.as_ref(), &event.author).is_some()
            {
                return event.author.clone();
            }
        }

        self.root_agent.name().to_string()
    }
}

fn next_id(prefix: &str) -> String {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{id}")
}

fn last_transfer_target(events: &[Event]) -> Option<String> {
    events
        .iter()
        .rev()
        .find_map(|event| event.actions.transfer_to_agent.clone())
}

struct AgentRelationships {
    parent: Option<String>,
    peers: Vec<String>,
}

fn agent_relationships(root: &dyn Agent, agent_name: &str) -> Option<AgentRelationships> {
    if root.name() == agent_name {
        return Some(AgentRelationships {
            parent: None,
            peers: Vec::new(),
        });
    }

    find_agent_relationships_inner(root, agent_name)
}

fn find_agent_relationships_inner(
    parent: &dyn Agent,
    agent_name: &str,
) -> Option<AgentRelationships> {
    let children = parent.sub_agents();
    for child in children {
        if child.name() == agent_name {
            return Some(AgentRelationships {
                parent: Some(parent.name().to_string()),
                peers: children
                    .iter()
                    .filter(|peer| peer.name() != agent_name)
                    .map(|peer| peer.name().to_string())
                    .collect(),
            });
        }
    }

    for child in children {
        if let Some(relationships) = find_agent_relationships_inner(child.as_ref(), agent_name) {
            return Some(relationships);
        }
    }

    None
}

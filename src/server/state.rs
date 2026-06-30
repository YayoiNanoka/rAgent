use std::sync::Arc;

use crate::{runner::Runner, session::SessionService};

pub struct ServerState<S: SessionService + 'static> {
    pub runner: Arc<Runner<S>>,
}

impl<S: SessionService + 'static> Clone for ServerState<S> {
    fn clone(&self) -> Self {
        Self {
            runner: Arc::clone(&self.runner),
        }
    }
}

impl<S: SessionService + 'static> ServerState<S> {
    pub fn new(runner: Runner<S>) -> Self {
        Self {
            runner: Arc::new(runner),
        }
    }
}

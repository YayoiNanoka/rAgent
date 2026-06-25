use crate::{Result, event::Event};

use super::InvocationContext;

pub trait Agent {
    fn name(&self) -> &str;

    fn description(&self) -> &str;

    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>>;
}

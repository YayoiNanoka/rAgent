use crate::{Result, event::Event};

pub type EventStream<'a> = Box<dyn Iterator<Item = Result<Event>> + 'a>;

pub fn event_stream_from_result(result: Result<Vec<Event>>) -> EventStream<'static> {
    match result {
        Ok(events) => Box::new(events.into_iter().map(Ok)),
        Err(err) => Box::new(std::iter::once(Err(err))),
    }
}

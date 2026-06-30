use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Error, model::ModelUsage};

use super::{SpanAttributes, SpanId, Telemetry};

#[derive(Debug, Default)]
pub struct NoopTelemetry {
    next_id: AtomicU64,
}

impl NoopTelemetry {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Telemetry for NoopTelemetry {
    fn start_span(&self, _name: &'static str, _attributes: SpanAttributes) -> SpanId {
        SpanId(self.next_id.fetch_add(1, Ordering::Relaxed) + 1)
    }

    fn end_span(&self, _span_id: SpanId) {}

    fn record_error(&self, _span_id: SpanId, _error: &Error) {}

    fn record_model_usage(&self, _span_id: SpanId, _usage: &ModelUsage) {}
}

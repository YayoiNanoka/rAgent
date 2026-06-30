use crate::{Error, model::ModelUsage};

use super::{SpanAttributes, SpanId};

pub trait Telemetry: Send + Sync {
    fn start_span(&self, name: &'static str, attributes: SpanAttributes) -> SpanId;

    fn end_span(&self, span_id: SpanId);

    fn record_error(&self, span_id: SpanId, error: &Error);

    fn record_model_usage(&self, span_id: SpanId, usage: &ModelUsage);
}

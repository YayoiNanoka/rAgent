use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

use crate::{Error, model::ModelUsage};

use super::{SpanAttributes, SpanId, Telemetry};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TelemetryRecord {
    SpanStarted {
        span_id: SpanId,
        name: &'static str,
        attributes: SpanAttributes,
    },
    SpanEnded {
        span_id: SpanId,
        name: &'static str,
    },
    ErrorRecorded {
        span_id: SpanId,
        name: &'static str,
        error: String,
    },
    ModelUsageRecorded {
        span_id: SpanId,
        name: &'static str,
        usage: ModelUsage,
    },
}

#[derive(Debug, Default)]
pub struct TestTelemetry {
    next_id: AtomicU64,
    span_names: Mutex<HashMap<SpanId, &'static str>>,
    records: Mutex<Vec<TelemetryRecord>>,
}

impl TestTelemetry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn records(&self) -> Vec<TelemetryRecord> {
        self.records
            .lock()
            .expect("test telemetry records lock poisoned")
            .clone()
    }

    fn span_name(&self, span_id: SpanId) -> &'static str {
        self.span_names
            .lock()
            .expect("test telemetry span names lock poisoned")
            .get(&span_id)
            .copied()
            .unwrap_or("<unknown>")
    }
}

impl Telemetry for TestTelemetry {
    fn start_span(&self, name: &'static str, attributes: SpanAttributes) -> SpanId {
        let span_id = SpanId(self.next_id.fetch_add(1, Ordering::Relaxed) + 1);
        self.span_names
            .lock()
            .expect("test telemetry span names lock poisoned")
            .insert(span_id, name);
        self.records
            .lock()
            .expect("test telemetry records lock poisoned")
            .push(TelemetryRecord::SpanStarted {
                span_id,
                name,
                attributes,
            });
        span_id
    }

    fn end_span(&self, span_id: SpanId) {
        let name = self.span_name(span_id);
        self.records
            .lock()
            .expect("test telemetry records lock poisoned")
            .push(TelemetryRecord::SpanEnded { span_id, name });
    }

    fn record_error(&self, span_id: SpanId, error: &Error) {
        let name = self.span_name(span_id);
        self.records
            .lock()
            .expect("test telemetry records lock poisoned")
            .push(TelemetryRecord::ErrorRecorded {
                span_id,
                name,
                error: error.to_string(),
            });
    }

    fn record_model_usage(&self, span_id: SpanId, usage: &ModelUsage) {
        let name = self.span_name(span_id);
        self.records
            .lock()
            .expect("test telemetry records lock poisoned")
            .push(TelemetryRecord::ModelUsageRecorded {
                span_id,
                name,
                usage: usage.clone(),
            });
    }
}

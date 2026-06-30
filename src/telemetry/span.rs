#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SpanId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanAttribute {
    pub key: String,
    pub value: String,
}

pub type SpanAttributes = Vec<SpanAttribute>;

pub fn span_attr(key: impl Into<String>, value: impl ToString) -> SpanAttribute {
    SpanAttribute {
        key: key.into(),
        value: value.to_string(),
    }
}

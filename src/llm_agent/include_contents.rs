#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncludeContents {
    None,
    Default,
}

impl Default for IncludeContents {
    fn default() -> Self {
        Self::Default
    }
}

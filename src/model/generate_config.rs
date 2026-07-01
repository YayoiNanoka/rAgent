#[derive(Debug, Clone, PartialEq)]
pub struct GenerateContentConfig {
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub max_output_tokens: Option<u32>,
    pub stop_sequences: Vec<String>,
}

impl Default for GenerateContentConfig {
    fn default() -> Self {
        Self {
            temperature: None,
            top_p: None,
            max_output_tokens: None,
            stop_sequences: Vec::new(),
        }
    }
}

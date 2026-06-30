#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelConfig {
    pub provider: String,
    pub protocol: String,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
}

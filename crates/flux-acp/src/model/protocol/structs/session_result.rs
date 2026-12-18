use crate::model::protocol::ParsedConfig;

/// Parsed result of `session/new`, `session/load`, or `session/resume`.
#[derive(Debug, Clone, Default)]
pub struct SessionResult {
    pub session_id: String,
    pub config: ParsedConfig,
    pub tier: Option<String>,
}

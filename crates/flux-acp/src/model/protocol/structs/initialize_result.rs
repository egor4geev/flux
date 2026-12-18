use flux_agent::AuthMethod;

/// Parsed result of `initialize`.
#[derive(Debug, Clone, Default)]
pub struct InitializeResult {
    pub agent_name: Option<String>,
    pub agent_version: Option<String>,
    pub load_session: bool,
    pub list_sessions: bool,
    pub resume_session: bool,
    pub close_session: bool,
    pub additional_directories: bool,
    pub images: bool,
    pub auth_methods: Vec<AuthMethod>,
}

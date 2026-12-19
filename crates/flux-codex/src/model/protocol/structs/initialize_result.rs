use std::path::PathBuf;

/// Parsed result of `initialize`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitializeResult {
    pub user_agent: Option<String>,
    pub cli_version: Option<String>,
    pub codex_home: Option<PathBuf>,
    pub platform_os: Option<String>,
}

use std::path::PathBuf;

/// A command to run inside Flux's integrated terminal (login, logout, or "Open in Terminal").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

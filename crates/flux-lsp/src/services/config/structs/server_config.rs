use std::collections::BTreeMap;

use crate::api::Install;
use crate::services::config::Activation;
#[cfg(doc)]
use crate::services::config::servers_for_path;

/// How to start a language server and which files it serves.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerConfig {
    /// Display name, also the key: "rust-analyzer".
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    /// File extensions (without the dot) and exact file names this server serves.
    pub extensions: Vec<String>,
    pub file_names: Vec<String>,
    /// Patterns of file names it serves (`*.component.html`, plugin API 0.4 —
    /// [`flux_platform::glob`]).
    pub file_patterns: Vec<String>,
    /// `initializationOptions` for `initialize`.
    pub initialization_options: Option<serde_json::Value>,
    /// Answers to `workspace/configuration`, by section (`{"python": {"analysis": …}}`); the client
    /// adds what it finds in the project at start (the Python virtual environment). `None` — the
    /// server's defaults.
    pub settings: Option<serde_json::Value>,
    /// How Flux installs the server when it is not on the machine; `None` — it can't.
    pub install: Option<Install>,
    /// More environment variables for the server's process (the user's settings, part 10.5:
    /// `CARGO_TARGET_DIR`, `NODE_OPTIONS`); they win over Flux's own `PATH`.
    pub env: BTreeMap<String, String>,
    /// A helper next to a language's own server (plugin API 0.4: a linter, a framework's classes):
    /// never a file's main server while it has another ([`servers_for_path`]); its completion and
    /// hover join the main server's.
    pub secondary: bool,
    /// What a project needs for the server to start in it (plugin API 0.4); `None` — nothing.
    pub activation: Option<Activation>,
}

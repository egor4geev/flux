//! A language server.

use serde_json::Value;

use crate::api::{ActivationSpec, InstallSpec};

/// A language server: the program, the files it serves, its settings, and how Flux installs it
/// when it isn't on the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct LanguageServerSpec {
    /// The server's name, also its key: "rust-analyzer" (its folder among installed servers, its
    /// row in Settings → Language Servers).
    pub id: String,
    pub command: String,
    pub args: Vec<String>,
    /// The languages whose files it serves (by language id, of any plugin).
    pub languages: Vec<String>,
    /// Instead of the languages' files: these extensions and file names. A server that serves
    /// only some of a language's files (bash-language-server: not `.zsh`).
    pub extensions: Vec<String>,
    pub file_names: Vec<String>,
    /// `initializationOptions` of `initialize`.
    pub initialization_options: Option<Value>,
    /// Answers to `workspace/configuration`, by section.
    pub settings: Option<Value>,
    pub install: Option<InstallSpec>,
    /// API 0.4: a helper next to a language's own server (a linter, a framework's classes) — never
    /// a file's main server, whatever the plugins' order.
    pub secondary: bool,
    /// API 0.4: the server starts for a project only if this finds it there; `None` — always.
    pub activation: Option<ActivationSpec>,
}

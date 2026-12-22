//! Why a file's main language server can't answer yet (`editor::lsp`).

/// Why a file's main server can't answer yet.
#[derive(Debug, Clone, PartialEq)]
pub enum FileServers {
    /// Starting or being installed: worth waiting a little.
    Starting(String),
    /// Not on the machine, and Flux won't install it.
    Missing(String),
    /// Stopped or failed to install, with the reason.
    Failed(String, String),
}

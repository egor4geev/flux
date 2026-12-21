use serde_json::Value;

use crate::types::{Effort, PermissionMode};

/// A control request Flux sends to the CLI.
#[derive(Debug, Clone, PartialEq)]
pub enum HostRequest {
    /// The first frame: registers hooks and in-process MCP servers. `Value` — the request's fields
    /// besides `subtype`.
    Initialize(Value),
    /// Stops the running turn (the CLI's Esc).
    Interrupt,
    SetPermissionMode(PermissionMode),
    /// `None` — the account's default model.
    SetModel(Option<String>),
    /// `None` — the model's default effort (`apply_flag_settings {effortLevel}`).
    SetEffort(Option<Effort>),
    ListModels,
    /// The subscription's usage: 0–100 per window, reset times, the server's rows.
    GetUsage,
    /// How full the context window is (`detail: "summary"`, no token counting calls).
    GetContextUsage,
    GetBinaryVersion,
    /// Paths for an `@` mention.
    FileSuggestions(String),
    RenameSession(String),
    /// Takes back a queued message by its uuid.
    CancelQueued(String),
    /// Stops a background command or agent.
    StopTask(String),
}

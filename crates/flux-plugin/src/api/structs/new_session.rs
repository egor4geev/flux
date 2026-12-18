//! A new session.

use crate::api::RemoteMode;

/// A new session.
#[derive(Debug, Clone, PartialEq)]
pub struct NewSession {
    /// Which agent to start (by id: "claude", "gemini", …); none — the default agent (API 0.7).
    pub agent: Option<String>,
    /// The project's folder, absolute: its window opens in the background when none has it.
    pub project: String,
    pub title: Option<String>,
    /// The first message, sent at once with the attachments and images; none — nothing is sent.
    pub prompt: Option<String>,
    /// Chips, by (label, Markdown the agent reads) — as `agent.new-session`'s attachments.
    pub attachments: Vec<(String, String)>,
    /// Pictures: absolute paths (in the plugin's data folder).
    pub images: Vec<String>,
    pub mode: RemoteMode,
}

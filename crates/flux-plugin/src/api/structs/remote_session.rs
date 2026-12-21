//! A session, as the plugin sees it.

use crate::api::{RemoteContext, RemoteMode, RemoteRequest, SessionState};

/// A session, as the plugin sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteSession {
    /// The agent's session id.
    pub id: String,
    /// Which agent owns this session: "claude", "gemini", … (API 0.7).
    pub agent: String,
    /// The agent's short display name: "Claude", "Gemini" (API 0.7).
    pub agent_name: String,
    /// The project's folder, absolute.
    pub project: String,
    /// The agent's title or the user's; empty until there is one.
    pub title: String,
    pub state: SessionState,
    /// One line on what it does now, as the pult's row says it: "Читает 6 файлов…"; empty when
    /// nothing runs.
    pub activity: String,
    pub mode: RemoteMode,
    /// The window it is open in, by the id `service.windows` gives; none — unloaded.
    pub window: Option<u64>,
    /// When it last did something: seconds since 1970-01-01 UTC.
    pub updated: i64,
    /// What it waits for the user to answer (state `Waiting`).
    pub request: Option<RemoteRequest>,
    /// It finished a turn the user hasn't looked at yet: the pult's green «Готово».
    pub unseen: bool,
    /// Context window usage when known (API 0.7).
    pub context: Option<RemoteContext>,
    /// Active model display name when known (API 0.7).
    pub model: Option<String>,
}

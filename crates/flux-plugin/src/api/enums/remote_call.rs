//! A plugin's call.

use crate::api::{AwakeMode, NewSession, RemoteAnswer, RemoteMode};

/// A plugin's call; the reply each kind gets is named after the arrow.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteCall {
    /// Start (true) or stop getting the events → `Done`.
    Watch(bool),
    /// Every session: live in any window, and the unloaded ones of the pults' «Сейчас» →
    /// `Sessions`.
    Sessions,
    /// The last `count` messages of a session → `Transcript`.
    Transcript { session: String, count: u32 },
    /// A message to the session (an unloaded one resumes; pictures — absolute paths) → `Done`.
    Send {
        session: String,
        text: String,
        images: Vec<String>,
    },
    /// → `Done`; fails for a request that is gone.
    Answer {
        session: String,
        request: String,
        answer: RemoteAnswer,
    },
    /// Stops the turn → `Done`.
    Interrupt { session: String },
    /// → `Done`; `Other` fails.
    SetMode { session: String, mode: RemoteMode },
    /// The session's new title (an unloaded one resumes for it) → `Done`.
    Rename { session: String, title: String },
    /// As the console's Close: a live session ends, and it leaves «Сейчас» for the history →
    /// `Done`.
    Close { session: String },
    /// → `Session` (the new session's id).
    NewSession(NewSession),
    /// The unified diff of a turn (none — the last one) → `Text`.
    TurnDiff { session: String, turn: Option<u32> },
    /// What rolling the turn back would do → `Rollback`.
    CheckRollback { session: String, turn: Option<u32> },
    /// Rolls the turn back without asking — the plugin has asked the user → `Done`.
    Rollback { session: String, turn: Option<u32> },
    /// → `Limits`: the agent is asked when stale (none — default agent).
    Limits { agent: Option<String> },
    /// → `AllLimits`: limits for every enabled agent that supports them (API 0.7).
    AllLimits,
    /// → `Region`; `again` — check the country again first (none — default agent).
    Region { agent: Option<String>, again: bool },
    /// → `AllRegions`: country check for every enabled agent (API 0.7).
    AllRegions { again: bool },
    /// The recent projects and the open ones → `Projects`.
    Projects,
    /// → `Done`.
    SetAwake(AwakeMode),
    /// → `System`.
    System,
}

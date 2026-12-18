use std::time::{Duration, Instant};

use crate::model::session::{Notice, ShellEntry, ToolEntry, TurnSummary, UserEntry};

#[derive(Debug, Clone, PartialEq)]
pub enum EntryKind {
    User(UserEntry),
    /// Assistant Markdown text.
    Text {
        text: String,
        streaming: bool,
    },
    /// Assistant reasoning / thinking summary.
    Thinking {
        text: String,
        tokens: u64,
        streaming: bool,
        duration: Option<Duration>,
        started: Instant,
    },
    Tool(Box<ToolEntry>),
    Notice(Notice),
    TurnEnd(TurnSummary),
    /// User-invoked `!` shell command.
    Shell(ShellEntry),
}

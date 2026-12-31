//! The UI-facing conversation model ([`Session`]), decoupled from any specific agent protocol.
//!
//! Built incrementally by [`Session::apply_event`] with no I/O, so every agent backend (Claude's
//! host protocol, ACP / Gemini, or a fake test backend) feeds the exact same chat, console, commit
//! panel, and remote-hub model.

/// The enums, one per file.
mod enums {
    pub(super) mod activity;
    pub(super) mod agent_sender;
    pub(super) mod answer;
    pub(super) mod change;
    pub(super) mod entry_kind;
    pub(super) mod shell_state;
    pub(super) mod status;
}
/// The structs, one per file.
mod structs {
    pub(super) mod changed_file;
    pub(super) mod conversation;
    pub(super) mod entry;
    pub(super) mod pending;
    pub(super) mod session_info;
    pub(super) mod shell_entry;
    pub(super) mod tool_entry;
    pub(super) mod user_entry;
}
/// The code: the methods of the types above (named as their files), the slimming of tool results
/// and the files a turn changed.
mod implementations {
    mod answer;
    mod conversation;
    mod session_info;
    mod status;
    mod stream_closing;
    pub(super) mod tool_result_slimming;
    pub(super) mod turn_changes;
    mod turn_start;
    mod user_entry;
}

pub use crate::api::{
    FileDiff, FileRestore, Notice, PendingKind, PermissionOption, PermissionOptionKind, Question,
    QuestionOption, SavedSession, TaskItem, TaskProgress, TaskStatus, ToolCall, ToolResult,
    ToolState, TurnFile, TurnSummary,
};
pub use enums::activity::Activity;
pub use enums::agent_sender::AgentSender;
pub use enums::answer::Answer;
pub use enums::change::Change;
pub use enums::entry_kind::EntryKind;
pub use enums::shell_state::ShellState;
pub use enums::status::Status;
pub use implementations::tool_result_slimming::slim_tool_result;
use implementations::turn_changes::{collect_restores, collect_turn_changes, restore_of};
pub use structs::changed_file::ChangedFile;
pub use structs::conversation::Session;
pub use structs::entry::{Entry, EntryId};
pub use structs::pending::Pending;
pub use structs::session_info::SessionInfo;
pub use structs::shell_entry::ShellEntry;
pub use structs::tool_entry::ToolEntry;
pub use structs::user_entry::UserEntry;

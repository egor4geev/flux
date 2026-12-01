//! Shared session model re-exported from [`flux_agent::session`] plus Claude-specific hook
//! constants and helpers.

pub use flux_agent::session::{
    Activity, Answer, Change, ChangedFile, Entry, EntryId, EntryKind, FileDiff, FileRestore,
    Notice, Pending, PendingKind, PermissionOption, PermissionOptionKind, Question, QuestionOption,
    SavedSession, Session, SessionInfo, ShellEntry, ShellState, Status, TaskItem, TaskProgress,
    TaskStatus, ToolCall, ToolEntry, ToolResult, ToolState, TurnFile, TurnSummary, UserEntry,
};

pub use crate::translate::{
    EDIT_HOOK, EDIT_HOOK_TIMEOUT, TOOLS_HOOK, initialize_request, parse_questions, parse_tool_call,
    permission_response,
};

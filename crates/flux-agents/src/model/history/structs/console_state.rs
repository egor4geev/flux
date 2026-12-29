use std::collections::BTreeMap;

use crate::model::history::ChatFolder;

// --- The console's sessions of a project (part «Пульт Claude» / «Агенты») ---

/// The console's sessions of a project between launches: "Now" (by CLI id, the latest first — the
/// ones open in tabs come back through [`OpenSessions`](crate::history::OpenSessions), the rest
/// unloaded), the archive, user-created chat folders, and persistent subagent parent links. Kept in
/// `~/Library/Application Support/flux/agent-console.json` (`FLUX_AGENT_CONSOLE_FILE` or
/// `FLUX_CLAUDE_CONSOLE_FILE`; in scenarios without it — neither read nor written).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConsoleState {
    /// Child -> message number -> (characters seen, prefix fingerprint). No transcript text.
    pub(crate) receipts: BTreeMap<String, BTreeMap<usize, (usize, u64)>>,
    pub now: Vec<String>,
    pub archived: Vec<String>,
    /// Agent ID for each remembered session (missing entries default to `"claude"`).
    pub agents: BTreeMap<String, String>,
    /// User-created folders in display order.
    pub folders: Vec<ChatFolder>,
    /// Cross-history mapping `session_id -> folder_id`.
    pub session_folders: BTreeMap<String, String>,
    pub(crate) subagents: BTreeMap<String, crate::model::history::SavedSubagent>,
    /// Persistent parent link `child_session_id -> parent_session_id` for level-2 subagents.
    pub session_parents: BTreeMap<String, String>,
}

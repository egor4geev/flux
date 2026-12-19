use std::collections::BTreeMap;

// --- The console's sessions of a project (part «Пульт Claude» / «Агенты») ---

/// The console's sessions of a project between launches: "Now" (by CLI id, the latest first — the
/// ones open in tabs come back through [`OpenSessions`](crate::agents::history::OpenSessions), the rest unloaded) and the archive. Kept in
/// `~/Library/Application Support/flux/agent-console.json` (`FLUX_AGENT_CONSOLE_FILE` or
/// `FLUX_CLAUDE_CONSOLE_FILE`; in scenarios without it — neither read nor written).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConsoleState {
    pub now: Vec<String>,
    pub archived: Vec<String>,
    /// Agent ID for each remembered session (missing entries default to `"claude"`).
    pub agents: BTreeMap<String, String>,
}

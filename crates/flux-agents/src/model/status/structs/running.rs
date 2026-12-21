use flux_agent::EntryId;

/// A call that runs: its entry, its label (a command's first line, a subagent's task) and what it
/// does now (a subagent's last tool).
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub entry: EntryId,
    pub label: String,
    pub detail: Option<String>,
}

/// A user-created folder in the Agents console (level 1 of the 2-level hierarchy).
/// Persisted in `agent-console.json` and shared across active and history sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFolder {
    pub id: String,
    pub name: String,
    pub collapsed: bool,
}

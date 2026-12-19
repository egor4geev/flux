/// Semantic role of a permission/execution mode. UI actions and plugins ("Plan with {agent}",
/// "Accept edits") look up a mode by role instead of hardcoding agent-specific mode IDs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize,
)]
pub enum ModeRole {
    /// Ask before edits and commands.
    #[default]
    Default,
    /// Approve file edits in the workspace without asking.
    AcceptEdits,
    /// Read-only planning before executing changes.
    Plan,
    /// Automated classifier / safe approvals.
    Auto,
    /// Deny anything that would ask.
    DontAsk,
    /// Skip all permission checks.
    BypassPermissions,
    /// Agent-specific mode that doesn't map to a standard role.
    Custom,
}

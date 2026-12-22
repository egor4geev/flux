use crate::plugins::ToolKey;

/// What the left island shows: the Claude console, a plugin's window (API 0.5), the commit window
/// or the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum LeftTool {
    Console,
    Plugin(ToolKey),
    Commit,
    Tree,
}

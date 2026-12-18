/// What the island under the editor shows: the Git window or the terminals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum BottomTool {
    Git,
    Terminal,
}

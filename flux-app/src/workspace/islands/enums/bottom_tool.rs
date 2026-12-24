/// What the island under the editor shows: the Problems panel, the Git window or the terminals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum BottomTool {
    Problems,
    Git,
    Terminal,
}

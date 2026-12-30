/// What the island under the editor shows: the Problems panel, the run panel, the Git window or the
/// terminals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum BottomTool {
    Problems,
    Run,
    Git,
    Terminal,
}

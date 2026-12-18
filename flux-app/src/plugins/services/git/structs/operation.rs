/// A plugin's Git operation: its id (`git-done` names it), and whether it asks nothing
/// (`…-quietly`, API 0.6).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Operation {
    pub id: u64,
    pub quiet: bool,
}

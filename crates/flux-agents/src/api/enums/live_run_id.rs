/// What an agent runs in the window: a tab of the run panel, or the debugging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiveRunId {
    Run(u64),
    Debug(u64),
}

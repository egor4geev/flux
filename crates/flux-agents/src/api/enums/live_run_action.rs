/// A button of the strip about what an agent runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveRunAction {
    /// Its panel comes into sight.
    Open,
    /// The user drives the debugging from now on, the agent waits.
    TakeOver,
    /// The agent goes on from where the program stands.
    GiveBack,
    Stop,
}

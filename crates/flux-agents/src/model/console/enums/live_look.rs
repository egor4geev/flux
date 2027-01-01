/// What a strip about what an agent runs is about: its sign and its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LiveLook {
    Program,
    Tests,
    Debugging,
    /// A debugging the user has taken over: the agent waits.
    Taken,
}

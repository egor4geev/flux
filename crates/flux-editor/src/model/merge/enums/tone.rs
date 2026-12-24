/// What a block's color says, the same on its three panes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// Both sides changed the lines, each in its own way: waits for a decision.
    Conflict,
    /// One side changed them: waits too, but there is nothing to argue about.
    Change,
    Done,
}

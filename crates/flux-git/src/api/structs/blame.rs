use crate::BlameCommit;

/// The annotations of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blame {
    /// The commits, each once.
    pub commits: Vec<BlameCommit>,
    /// For every line of the text (0-based): its commit in [`Self::commits`]; `None` — not
    /// committed yet.
    pub lines: Vec<Option<usize>>,
}

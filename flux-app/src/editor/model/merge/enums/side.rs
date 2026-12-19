// --- The model: blocks of the merge and what was taken from each side ---

/// A side of the merge: ours on the left, theirs on the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

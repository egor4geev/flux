#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChunkKind {
    /// Only ours changed these lines.
    Ours,
    /// Only theirs changed them.
    Theirs,
    /// Both made the same change.
    Both,
    /// Both changed them, differently.
    Conflict,
}

/// What a chip names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChipKind {
    /// The branch checked out (or HEAD): solid accent.
    Current,
    Local,
    Remote,
    Tag,
}

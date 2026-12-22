/// What a hunk did, for its color: added (green), deleted (gray), modified (blue).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkKind {
    Added,
    Deleted,
    Modified,
}

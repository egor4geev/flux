#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents) enum LineKind {
    Context,
    Added,
    Removed,
    /// Lines skipped between two hunks.
    Gap,
}

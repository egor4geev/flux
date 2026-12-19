#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents) enum PreviewKind {
    Removed,
    Added,
    /// "… N more lines".
    More,
}

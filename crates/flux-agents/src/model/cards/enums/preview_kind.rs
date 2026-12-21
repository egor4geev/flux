#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewKind {
    Removed,
    Added,
    /// "… N more lines".
    More,
}

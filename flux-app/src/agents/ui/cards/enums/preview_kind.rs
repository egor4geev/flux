#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agents::ui::cards) enum PreviewKind {
    Removed,
    Added,
    /// "… N more lines".
    More,
}

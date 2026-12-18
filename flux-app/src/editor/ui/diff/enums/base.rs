use std::sync::Arc;

// --- The viewer ---

/// What the HEAD side is.
#[derive(Clone)]
pub(in crate::editor::ui::diff) enum Base {
    /// Not read yet (or the repositories are still being found).
    Loading,
    /// The HEAD version, without `\r` before `\n`; empty for a file that isn't in HEAD.
    Text(Arc<str>),
    /// In HEAD, but not comparable: binary or too large.
    Unreadable,
    /// The file isn't in a repository.
    NoRepository,
}

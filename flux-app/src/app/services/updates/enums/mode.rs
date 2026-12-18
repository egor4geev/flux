/// Who asked for a check, which decides how its answer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::app::services::updates) enum Mode {
    /// The daily check: a new version gets a card, the rest stays quiet.
    Auto,
    /// Settings → Updates → Check Now: the answer shows on the page.
    Inline,
    /// Check for Updates…: the release notes, «up to date», or the error.
    Manual,
}

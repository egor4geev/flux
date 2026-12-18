// --- The rows ---

/// Where a row goes in the popup: quick fixes first (the server's preferred one on top), then
/// refactorings, source actions, the rest; Claude at the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    PreferredFix,
    QuickFix,
    Refactor,
    Source,
    Other,
    Claude,
}

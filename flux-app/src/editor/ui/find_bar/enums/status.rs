use gpui::SharedString;

/// The outcome of the last search, for the counter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::editor::ui::find_bar) enum Status {
    /// The query is empty (or the search in a new tab hasn't finished yet).
    Idle,
    /// The matches and the current one are in the editor; `truncated` means not all were found.
    Found { truncated: bool },
    /// The query could not be built (error in the regular expression).
    Error(SharedString),
}

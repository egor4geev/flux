/// What to do with the selection when the search results arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::find_bar) enum SearchMode {
    /// The query or a toggle changed: the current match is the first one that ends after the start
    /// of the selection (a cursor inside a word finds the word itself); it gets selected.
    Incremental,
    /// The document or the tab changed: leave the selection alone; the current match is the one
    /// that coincides with the selection.
    KeepSelection,
    /// Cmd+G with the bar closed: find and go to the next match (`backward`: the previous one).
    Step { backward: bool },
    /// After "replace": select the first match that starts at or after this position.
    SelectFrom(usize),
}

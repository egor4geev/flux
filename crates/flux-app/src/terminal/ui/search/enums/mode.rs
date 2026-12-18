/// What to do with the current match after a search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::terminal::ui::search) enum Mode {
    /// The bar opened, or the query or a toggle changed: the current match is the nearest one at or
    /// above the previous current match (or the bottom of the view), and it is scrolled into view.
    Find,
    /// New output: the current match keeps its place and nothing scrolls.
    Refresh,
}

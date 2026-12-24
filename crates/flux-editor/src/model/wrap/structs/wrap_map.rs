use crate::model::wrap::{Gaps, Item, LineWraps, Widths, WrapParams};

/// The display rows of a document. Rows are what the editor draws, scrolls and moves the cursor
/// up and down by; the scrollbar maps them to its height.
#[derive(Debug, Clone, Default)]
pub struct WrapMap {
    pub(in crate::model::wrap) enabled: bool,
    /// What the rows were counted with; `None` — not laid out yet (a row per line until then).
    pub(in crate::model::wrap) params: Option<WrapParams>,
    /// For each line, where its rows start (while enabled and laid out).
    pub(in crate::model::wrap) lines: Vec<LineWraps>,
    /// The first display row of each line, and the total after the last.
    pub(in crate::model::wrap) starts: Vec<usize>,
    /// The document's lines.
    pub(in crate::model::wrap) line_count: usize,
    /// The lines from this one on may still be wrapped at an old width: a long document is wrapped
    /// over several frames.
    pub(in crate::model::wrap) pending: Option<usize>,
    pub(in crate::model::wrap) widths: Option<Widths>,
    /// What the view's host draws apart: hidden lines, empty rows.
    pub(in crate::model::wrap) gaps: Gaps,
    /// A line's characters while it is being wrapped.
    pub(in crate::model::wrap) scratch: Vec<Item>,
}

use crate::editor::model::wrap::{Item, LineWraps, Widths, WrapParams};

/// The display rows of a document. Rows are what the editor draws, scrolls and moves the cursor
/// up and down by; the scrollbar maps them to its height.
#[derive(Debug, Clone, Default)]
pub struct WrapMap {
    pub(in crate::editor::model::wrap) enabled: bool,
    /// What the rows were counted with; `None` — not laid out yet (a row per line until then).
    pub(in crate::editor::model::wrap) params: Option<WrapParams>,
    /// For each line, where its rows start (while enabled and laid out).
    pub(in crate::editor::model::wrap) lines: Vec<LineWraps>,
    /// The first display row of each line, and the total after the last.
    pub(in crate::editor::model::wrap) starts: Vec<usize>,
    /// The document's lines.
    pub(in crate::editor::model::wrap) line_count: usize,
    /// The lines from this one on may still be wrapped at an old width: a long document is wrapped
    /// over several frames.
    pub(in crate::editor::model::wrap) pending: Option<usize>,
    pub(in crate::editor::model::wrap) widths: Option<Widths>,
    /// A line's characters while it is being wrapped.
    pub(in crate::editor::model::wrap) scratch: Vec<Item>,
}

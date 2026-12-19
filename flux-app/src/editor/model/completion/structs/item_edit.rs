use std::ops::Range;

// --- Accepting ---

/// What accepting an item replaces, in the coordinates of the request's text.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct ItemEdit {
    /// The replaced range for Enter and for Tab; without a text edit from the server, the word
    /// at the cursor is replaced.
    pub(in crate::editor::model::completion) insert: Option<Range<usize>>,
    pub(in crate::editor::model::completion) replace: Option<Range<usize>>,
    pub(in crate::editor) text: String,
    pub(in crate::editor) snippet: bool,
    /// Continue the indentation of the line on the inserted lines.
    pub(in crate::editor::model::completion) adjust_indentation: bool,
}

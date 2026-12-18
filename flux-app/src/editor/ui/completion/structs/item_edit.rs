use std::ops::Range;

// --- Accepting ---

/// What accepting an item replaces, in the coordinates of the request's text.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::ui::completion) struct ItemEdit {
    /// The replaced range for Enter and for Tab; without a text edit from the server, the word
    /// at the cursor is replaced.
    pub(in crate::editor::ui::completion) insert: Option<Range<usize>>,
    pub(in crate::editor::ui::completion) replace: Option<Range<usize>>,
    pub(in crate::editor::ui::completion) text: String,
    pub(in crate::editor::ui::completion) snippet: bool,
    /// Continue the indentation of the line on the inserted lines.
    pub(in crate::editor::ui::completion) adjust_indentation: bool,
}

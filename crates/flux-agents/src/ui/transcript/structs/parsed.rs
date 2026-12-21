use std::rc::Rc;

use flux_base::markdown::Block;

/// Claude's text as Markdown blocks.
pub(in crate::ui::transcript) struct Parsed {
    /// The length of the text they were parsed from.
    pub(in crate::ui::transcript) len: usize,
    pub(in crate::ui::transcript) blocks: Rc<Vec<Block>>,
    /// Code blocks have their colors (done off the UI thread once the text is complete).
    pub(in crate::ui::transcript) highlighted: bool,
    pub(in crate::ui::transcript) highlighting: bool,
}

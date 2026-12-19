use std::rc::Rc;

use crate::base::markdown::Block;

/// Claude's text as Markdown blocks.
pub(in crate::agents::ui::transcript) struct Parsed {
    /// The length of the text they were parsed from.
    pub(in crate::agents::ui::transcript) len: usize,
    pub(in crate::agents::ui::transcript) blocks: Rc<Vec<Block>>,
    /// Code blocks have their colors (done off the UI thread once the text is complete).
    pub(in crate::agents::ui::transcript) highlighted: bool,
    pub(in crate::agents::ui::transcript) highlighting: bool,
}

use std::cell::Cell;
use std::rc::Rc;

use flux_agent::EntryId;
use gpui::{AnyElement, TextLayout};

use crate::ui::transcript::MatchLine;

/// A text with the current match of the search: once laid out, it leaves the place of the match.
pub(in crate::ui::transcript) struct MatchProbe {
    pub(in crate::ui::transcript) text: AnyElement,
    pub(in crate::ui::transcript) layout: TextLayout,
    /// The match's first byte in the text.
    pub(in crate::ui::transcript) at: usize,
    pub(in crate::ui::transcript) of: (EntryId, usize),
    pub(in crate::ui::transcript) line: Rc<Cell<Option<MatchLine>>>,
}

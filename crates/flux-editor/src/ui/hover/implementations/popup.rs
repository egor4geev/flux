use std::ops::Range;

use flux_core::Selection;

use crate::diagnostics::Diagnostic;
use crate::ui::hover::{Popup, Trigger};

impl Popup {
    /// A popup with the problems only: the rest comes with the answers.
    pub(in crate::ui::hover) fn new(
        id: usize,
        trigger: Trigger,
        range: Range<usize>,
        selection: Selection,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        Self {
            id,
            trigger,
            range,
            selection,
            fixes: vec![None; diagnostics.len()],
            diagnostics,
            blocks: Vec::new(),
            request: None,
            loading: false,
            tasks: Vec::new(),
            link_blocks: Vec::new(),
            link_waiting: false,
            blocks_since: None,
            link_since: None,
        }
    }

    /// The popup shows something: what comes now is added to it.
    pub(in crate::ui::hover) fn has_content(&self) -> bool {
        !self.blocks.is_empty() || !self.diagnostics.is_empty() || !self.link_blocks.is_empty()
    }
}

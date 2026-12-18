use std::ops::Range;
use std::time::Instant;

use flux_core::Selection;
use gpui::Task;

use crate::base::markdown::Block;
use crate::editor::diagnostics::Diagnostic;
use crate::editor::ui::hover::Trigger;

pub(in crate::editor::ui::hover) struct Popup {
    pub(in crate::editor::ui::hover) id: usize,
    pub(in crate::editor::ui::hover) trigger: Trigger,
    /// The symbol: the popup is anchored at its start, the mouse may move within it.
    pub(in crate::editor::ui::hover) range: Range<usize>,
    /// The selection when shown: a cursor movement hides the popup.
    pub(in crate::editor::ui::hover) selection: Selection,
    pub(in crate::editor::ui::hover) diagnostics: Vec<Diagnostic>,
    pub(in crate::editor::ui::hover) blocks: Vec<Block>,
    /// The hover request in flight.
    pub(in crate::editor::ui::hover) request: Option<Task<()>>,
    /// The tooltip of the plugin's link at the symbol, first in the popup.
    pub(in crate::editor::ui::hover) link_blocks: Vec<Block>,
    /// The link's plugin hasn't answered yet.
    pub(in crate::editor::ui::hover) link_waiting: bool,
    /// When the documentation and the link's tooltip came, if the popup was showing something
    /// already: they fade in.
    pub(in crate::editor::ui::hover) blocks_since: Option<Instant>,
    pub(in crate::editor::ui::hover) link_since: Option<Instant>,
}

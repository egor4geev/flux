use std::ops::Range;
use std::time::Instant;

use flux_core::Selection;
use gpui::Task;

use crate::diagnostics::Diagnostic;
use crate::model::code_actions::ServerFix;
use crate::ui::hover::Trigger;
use flux_base::markdown::Block;

pub(in crate::ui::hover) struct Popup {
    pub(in crate::ui::hover) id: usize,
    pub(in crate::ui::hover) trigger: Trigger,
    /// The symbol: the popup is anchored at its start, the mouse may move within it.
    pub(in crate::ui::hover) range: Range<usize>,
    /// The selection when shown: a cursor movement hides the popup.
    pub(in crate::ui::hover) selection: Selection,
    pub(in crate::ui::hover) diagnostics: Vec<Diagnostic>,
    /// The best fix of each of the problems, as the servers name them.
    pub(in crate::ui::hover) fixes: Vec<Option<ServerFix>>,
    pub(in crate::ui::hover) blocks: Vec<Block>,
    /// The hover request in flight.
    pub(in crate::ui::hover) request: Option<Task<()>>,
    /// Asked with F1, the server takes its time: the popup says so.
    pub(in crate::ui::hover) loading: bool,
    /// The requests for the fixes, and the wait before `loading`.
    pub(in crate::ui::hover) tasks: Vec<Task<()>>,
    /// The tooltip of the plugin's link at the symbol, first in the popup.
    pub(in crate::ui::hover) link_blocks: Vec<Block>,
    /// The link's plugin hasn't answered yet.
    pub(in crate::ui::hover) link_waiting: bool,
    /// When the documentation and the link's tooltip came, if the popup was showing something
    /// already: they fade in.
    pub(in crate::ui::hover) blocks_since: Option<Instant>,
    pub(in crate::ui::hover) link_since: Option<Instant>,
}

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Pixels};

// --- The status item ---

/// The status item's place on screen and whether the popup is open: the popup opens above the
/// item, and a press on the item while the popup is open only closes it.
#[derive(Default)]
pub(crate) struct StatusUi {
    pub(in crate::editor::ui::lsp::status) bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(in crate::editor::ui::lsp::status) popup_open: Rc<Cell<bool>>,
}

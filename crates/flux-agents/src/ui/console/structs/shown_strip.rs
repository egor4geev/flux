use std::time::Instant;

use crate::ui::console::LiveRow;

/// A strip as last drawn.
pub(in crate::ui::console) struct ShownStrip {
    pub(in crate::ui::console) row: LiveRow,
    /// When it came; `None` — it was there when its row came into sight.
    pub(in crate::ui::console) since: Option<Instant>,
    /// When its run was over: it is drawn on, taking no input, as it collapses.
    pub(in crate::ui::console) gone: Option<Instant>,
}

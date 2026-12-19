use std::time::Instant;

use crate::editor::ui::scrollbar::Look;

/// What the problems widget keeps between frames.
#[derive(Default)]
pub(in crate::editor::ui::scrollbar) struct WidgetState {
    /// The check is up: the servers found the file clean — it stays while they are busy again.
    pub(in crate::editor::ui::scrollbar) clean: bool,
    /// What the widget shows, and since when.
    pub(in crate::editor::ui::scrollbar) shown: Option<(Look, Instant)>,
    /// What it showed before, fading out.
    pub(in crate::editor::ui::scrollbar) leaving: Option<crate::base::motion::Leaving<Look>>,
}

use std::time::Instant;

use crate::ui::scrollbar::Look;

/// What the problems widget keeps between frames.
#[derive(Default)]
pub(in crate::ui::scrollbar) struct WidgetState {
    /// The check is up: the servers found the file clean — it stays while they are busy again.
    pub(in crate::ui::scrollbar) clean: bool,
    /// What the widget shows, and since when.
    pub(in crate::ui::scrollbar) shown: Option<(Look, Instant)>,
    /// What it showed before, fading out.
    pub(in crate::ui::scrollbar) leaving: Option<flux_base::motion::Leaving<Look>>,
}

use std::time::Instant;

use gpui::Entity;

use crate::agents::session::ClaudeSession;

pub(in crate::agents::ui::status) struct StatusTooltip {
    pub(in crate::agents::ui::status) session: Entity<ClaudeSession>,
    pub(in crate::agents::ui::status) finished: Option<Instant>,
    pub(in crate::agents::ui::status) hint: bool,
    /// Shown at once after another tooltip (moving along the tabs): it only fades in.
    pub(in crate::agents::ui::status) handoff: bool,
}

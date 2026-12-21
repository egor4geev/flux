use std::time::Instant;

use gpui::Entity;

use crate::session::ClaudeSession;

pub(in crate::ui::status) struct StatusTooltip {
    pub(in crate::ui::status) session: Entity<ClaudeSession>,
    pub(in crate::ui::status) finished: Option<Instant>,
    pub(in crate::ui::status) hint: bool,
    /// Shown at once after another tooltip (moving along the tabs): it only fades in.
    pub(in crate::ui::status) handoff: bool,
}

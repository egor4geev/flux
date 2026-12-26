use std::collections::HashSet;
use std::time::Instant;

use crate::model::progress::ProgressOverride;

/// Pure per-chat state of the progress strip (independent of gpui views and animations).
#[derive(Debug, Default)]
pub struct ProgressState {
    pub(crate) override_data: Option<ProgressOverride>,
    pub(crate) expanded: bool,
    /// Turn count at which the user dismissed a completed strip; resets on new activity.
    pub(crate) dismissed_turn: Option<usize>,
    /// The session's question the strip shows: its drawer closes once it is answered.
    pub(crate) shown_question: Option<String>,
    /// Board/MCP question ids already answered, preventing duplicate delivery.
    pub(crate) answered_custom_ids: HashSet<String>,
    /// When the strip's progress data last changed (used for the "updated N min ago" hint).
    pub(crate) last_change: Option<Instant>,
}

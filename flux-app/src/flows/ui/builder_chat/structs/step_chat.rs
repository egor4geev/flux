use gpui::Entity;

use crate::agents::chat::ClaudeChat;

/// An agent step's conversation in the builder's panel («Chat ↗»): read-only.
pub(in crate::flows::ui) struct StepChat {
    /// `None`: nothing to show — the session left memory and the step's folder isn't known.
    pub chat: Option<Entity<ClaudeChat>>,
    pub title: String,
    pub agent: String,
    /// The builder was in sight before: closing the step's chat brings it back.
    pub builder_was_open: bool,
}

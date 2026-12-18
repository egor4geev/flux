use flux_plugin::api::ui::TranscriptState;

use crate::plugins::ui::conversation::view::TranscriptOverlay;

impl TranscriptOverlay {
    /// Whether this overlay adds an expanded transcript block below the voice/video control.
    pub(in crate::plugins::ui::conversation::view) fn expands_layout(&self) -> bool {
        self.state == TranscriptState::Ready && !self.collapsed
    }
}

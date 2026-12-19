use flux_plugin::api::ui::TranscriptState;

use crate::plugins::model::conversation::view::TranscriptOverlay;

impl TranscriptOverlay {
    /// Whether this overlay adds an expanded transcript block below the voice/video control.
    pub(in crate::plugins) fn expands_layout(&self) -> bool {
        self.state == TranscriptState::Ready && !self.collapsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ready_transcript_expands_only_when_open() {
        let mut overlay = TranscriptOverlay {
            state: TranscriptState::Ready,
            text: Some("words".into()),
            action: String::new(),
            collapsed: true,
        };
        assert!(!overlay.expands_layout());
        overlay.collapsed = false;
        assert!(overlay.expands_layout());
    }
}

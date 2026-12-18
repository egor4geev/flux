use flux_media::voice::VoicePlayer;
use gpui::SharedString;

/// The voice message played or paused.
pub(in crate::plugins::ui::conversation::media) struct Voice {
    pub(in crate::plugins::ui::conversation::media) message: String,
    pub(in crate::plugins::ui::conversation::media) part: usize,
    /// The author, for the bar and the status line.
    pub(in crate::plugins::ui::conversation::media) who: SharedString,
    pub(in crate::plugins::ui::conversation::media) player: VoicePlayer,
}

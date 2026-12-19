use flux_media::voice::VoicePlayer;
use gpui::SharedString;

/// The voice message played or paused.
pub(in crate::plugins) struct Voice {
    pub(in crate::plugins) message: String,
    pub(in crate::plugins) part: usize,
    /// The author, for the bar and the status line.
    pub(in crate::plugins) who: SharedString,
    pub(in crate::plugins) player: VoicePlayer,
}

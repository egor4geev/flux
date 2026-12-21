use flux_media::voice::VoicePlayer;
use gpui::SharedString;

/// The voice message played or paused.
pub(crate) struct Voice {
    pub(crate) message: String,
    pub(crate) part: usize,
    /// The author, for the bar and the status line.
    pub(crate) who: SharedString,
    pub(crate) player: VoicePlayer,
}

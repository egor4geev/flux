use std::time::Duration;

use gpui::SharedString;

/// What plays with sound now (or is paused): the bar's and the status bar's line
/// ([`crate::media::now_playing`]).
pub(crate) struct NowPlaying {
    pub message: String,
    pub part: usize,
    pub who: SharedString,
    /// A round video message (else a voice message).
    pub round: bool,
    pub position: Duration,
    pub duration: Duration,
    pub playing: bool,
}

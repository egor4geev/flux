use std::time::Duration;

use gpui::SharedString;

/// What plays with sound right now for the status bar indicator.
pub struct NowPlayingInfo {
    pub who: SharedString,
    pub position: Duration,
    pub playing: bool,
}

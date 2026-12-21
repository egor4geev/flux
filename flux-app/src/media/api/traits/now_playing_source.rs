use gpui::Context;

use crate::media::api::NowPlayingInfo;

/// An entity whose audio playback can be displayed and controlled from the global status bar.
pub trait NowPlayingSource: Sized + 'static {
    fn now_playing_info(&self) -> Option<NowPlayingInfo>;
    fn toggle_now_playing(&mut self, cx: &mut Context<Self>);
    fn stop_now_playing(&mut self, cx: &mut Context<Self>);
}

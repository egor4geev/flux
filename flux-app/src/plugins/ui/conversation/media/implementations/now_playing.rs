use gpui::{App, Context, WeakEntity};

use crate::media::api::{NowPlayingInfo, NowPlayingSource, PlayingSource};
use crate::media::now_playing;
use crate::plugins::conversation::Conversation;

impl NowPlayingSource for Conversation {
    fn now_playing_info(&self) -> Option<NowPlayingInfo> {
        let now = self.now_playing()?;
        Some(NowPlayingInfo {
            who: now.who,
            position: now.position,
            playing: now.playing,
        })
    }

    fn toggle_now_playing(&mut self, cx: &mut Context<Self>) {
        Conversation::toggle_now_playing(self, cx);
    }

    fn stop_now_playing(&mut self, cx: &mut Context<Self>) {
        self.stop_sound(cx);
    }
}

pub(in crate::plugins::ui::conversation::media) fn set_now_playing(
    conversation: WeakEntity<Conversation>,
    cx: &mut App,
) {
    now_playing::set(PlayingSource::from_entity(conversation), cx);
}

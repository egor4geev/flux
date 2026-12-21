use std::rc::Rc;

use gpui::{App, EntityId, WeakEntity};

use crate::media::api::{NowPlayingInfo, NowPlayingSource, PlayingSource};

impl PlayingSource {
    /// Wraps a weak entity handle so the status bar can inspect and control playback without
    /// knowing the concrete view type or keeping it alive.
    pub fn from_entity<T: NowPlayingSource>(weak: WeakEntity<T>) -> Self {
        let id = weak.entity_id();
        let info_weak = weak.clone();
        let toggle_weak = weak.clone();
        let stop_weak = weak;
        Self {
            id,
            info: Rc::new(move |cx| info_weak.upgrade()?.read(cx).now_playing_info()),
            toggle: Rc::new(move |cx| {
                toggle_weak
                    .update(cx, |source, cx| source.toggle_now_playing(cx))
                    .ok();
            }),
            stop: Rc::new(move |cx| {
                stop_weak
                    .update(cx, |source, cx| source.stop_now_playing(cx))
                    .ok();
            }),
        }
    }

    pub(in crate::media::ui::now_playing) fn id(&self) -> EntityId {
        self.id
    }

    pub(in crate::media::ui::now_playing) fn info(&self, cx: &App) -> Option<NowPlayingInfo> {
        (self.info)(cx)
    }

    pub(in crate::media::ui::now_playing) fn toggle(&self, cx: &mut App) {
        (self.toggle)(cx)
    }

    pub(in crate::media::ui::now_playing) fn stop(&self, cx: &mut App) {
        (self.stop)(cx)
    }
}

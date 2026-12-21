use std::rc::Rc;

use gpui::{App, EntityId};

use crate::media::api::NowPlayingInfo;

/// Reads the current playback snapshot for the status bar indicator.
pub(crate) type NowPlayingInfoFn = Rc<dyn Fn(&App) -> Option<NowPlayingInfo>>;

/// Toggles or stops playback on the owning source entity.
pub(crate) type NowPlayingActionFn = Rc<dyn Fn(&mut App)>;

/// Type-erased weak handle to the entity currently playing sound across windows.
#[derive(Clone)]
pub struct PlayingSource {
    pub(crate) id: EntityId,
    pub(crate) info: NowPlayingInfoFn,
    pub(crate) toggle: NowPlayingActionFn,
    pub(crate) stop: NowPlayingActionFn,
}

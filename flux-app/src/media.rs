//! Pictures and video: the picture tab, the media viewer popup, video and sound playback, and the count of the decoded
//! pictures Flux holds.

/// Cache counts, viewer items and events shared with the rest of the window.
pub(crate) mod api;
/// The decoded pictures held by each cache.
mod model {
    pub(crate) mod image_memory;
}
/// The picture tab, media popup, video player and playback controls.
mod ui {
    pub(crate) mod image_popup;
    pub(crate) mod image_view;
    pub(crate) mod now_playing;
    pub(crate) mod video_view;
}

pub(crate) use model::image_memory;
pub(crate) use ui::{image_popup, image_view, now_playing, video_view};

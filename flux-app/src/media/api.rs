//! What the memory report, galleries, playback sources and editor tabs share with the media viewer.

/// The enums, one per file.
mod enums {
    pub(crate) mod image_cache;
    pub(crate) mod image_view_event;
    pub(crate) mod media_item;
}
/// The structs, one per file.
mod structs {
    pub(crate) mod image_cache_facts;
    pub(crate) mod media_shown;
    pub(crate) mod now_playing_info;
    pub(crate) mod playing_source;
    pub(crate) mod video_item;
}
/// The traits, one per file.
mod traits {
    pub(crate) mod now_playing_source;
}

pub(crate) use enums::image_cache::ImageCache;
pub(crate) use enums::image_view_event::ImageViewEvent;
pub(crate) use enums::media_item::MediaItem;
pub(crate) use structs::image_cache_facts::ImageCacheFacts;
pub(crate) use structs::media_shown::MediaShown;
pub(crate) use structs::now_playing_info::NowPlayingInfo;
pub(crate) use structs::playing_source::PlayingSource;
pub(crate) use structs::video_item::VideoItem;
pub(crate) use traits::now_playing_source::NowPlayingSource;

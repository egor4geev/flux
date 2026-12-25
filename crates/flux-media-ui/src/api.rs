//! What the memory report, galleries, playback sources and editor tabs share with the media viewer.

/// The enums, one per file.
mod enums {
    pub mod image_cache;
    pub mod image_view_event;
    pub mod media_item;
}
/// The structs, one per file.
mod structs {
    pub mod image_cache_facts;
    pub mod media_about;
    pub mod media_shown;
    pub mod now_playing_info;
    pub mod playing_source;
    pub mod video_item;
}
/// The traits, one per file.
mod traits {
    pub mod now_playing_source;
}

pub use enums::image_cache::ImageCache;
pub use enums::image_view_event::ImageViewEvent;
pub use enums::media_item::MediaItem;
pub use structs::image_cache_facts::ImageCacheFacts;
pub use structs::media_about::MediaAbout;
pub use structs::media_shown::MediaShown;
pub use structs::now_playing_info::NowPlayingInfo;
pub use structs::playing_source::PlayingSource;
pub use structs::video_item::VideoItem;
pub use traits::now_playing_source::NowPlayingSource;

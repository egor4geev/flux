//! What the memory report, galleries and editor tabs share with the media viewer.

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
    pub(crate) mod video_item;
}

pub(crate) use enums::image_cache::ImageCache;
pub(crate) use enums::image_view_event::ImageViewEvent;
pub(crate) use enums::media_item::MediaItem;
pub(crate) use structs::image_cache_facts::ImageCacheFacts;
pub(crate) use structs::media_shown::MediaShown;
pub(crate) use structs::video_item::VideoItem;

//! The decoded pictures Flux holds (the memory report, release 0.9.0 part B): plugins' pictures
//! (FluxGram's avatars, photos and link previews), FluxGram's media playing (video frames,
//! animated stickers), the picture viewer's and the video viewer's tabs, the pictures in agents'
//! transcripts, gpui's cache of interface pictures. Each cache says how many pictures it holds decoded and what their pixels take;
//! a picture also takes a tile in each window's sprite atlas while it is drawn — the report's
//! window graphics count those.
//!
//! Read on the window's thread by [`crate::app::memory_report::app_facts`]: counting only, nothing is
//! decoded or copied.

/// The structs, one per file.
mod structs {
    pub(super) mod tally;
}
/// Methods, trait implementations and cache accounting.
mod implementations {
    pub(super) mod cache_usage;
    mod tally;
}

pub(crate) use crate::media::api::{ImageCache, ImageCacheFacts};
pub(crate) use implementations::cache_usage::{collect, render_image_bytes};
pub(crate) use structs::tally::Tally;

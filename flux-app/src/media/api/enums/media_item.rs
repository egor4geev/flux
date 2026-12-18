//! What the popup can show.

use crate::media::api::VideoItem;
use crate::media::image_view::ImageSource;

/// An item of the media viewer: a picture, or a video.
#[derive(Clone, PartialEq)]
pub enum MediaItem {
    Picture(ImageSource),
    Video(VideoItem),
}

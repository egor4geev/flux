//! A video and its poster in the popup.

use std::path::PathBuf;

use crate::media::image_view::ImageSource;

/// A video of the media viewer.
#[derive(Clone, PartialEq)]
pub struct VideoItem {
    /// Its file; none — on the way (the poster and a spinner until then).
    pub path: Option<PathBuf>,
    pub poster: Option<ImageSource>,
    /// In seconds.
    pub duration: u32,
    /// A GIF: plays looped.
    pub gif: bool,
}

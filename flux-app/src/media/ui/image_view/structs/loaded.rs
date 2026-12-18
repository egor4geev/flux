use std::time::SystemTime;

use crate::media::ui::image_view::Decoded;

/// What reading and decoding gave.
pub(in crate::media::ui::image_view) struct Loaded {
    pub(in crate::media::ui::image_view) picture: Result<Decoded, String>,
    pub(in crate::media::ui::image_view) bytes: u64,
    pub(in crate::media::ui::image_view) format: &'static str,
    pub(in crate::media::ui::image_view) modified: Option<SystemTime>,
}

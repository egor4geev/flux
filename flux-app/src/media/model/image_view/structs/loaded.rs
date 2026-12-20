use std::time::SystemTime;

use crate::media::model::image_view::Decoded;

/// What reading and decoding gave.
pub(in crate::media) struct Loaded {
    pub(in crate::media) picture: Result<Decoded, String>,
    pub(in crate::media) bytes: u64,
    pub(in crate::media) format: &'static str,
    pub(in crate::media) modified: Option<SystemTime>,
}

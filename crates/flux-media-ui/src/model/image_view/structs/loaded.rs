use std::time::SystemTime;

use crate::model::image_view::Decoded;

/// What reading and decoding gave.
pub struct Loaded {
    pub picture: Result<Decoded, String>,
    pub bytes: u64,
    pub format: &'static str,
    pub modified: Option<SystemTime>,
}

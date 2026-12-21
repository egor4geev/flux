//! No native decoders on this system: audio containers and video frames say `Unsupported`.

use std::path::Path;

use crate::MediaError;
use crate::services::extract::{DecodedAudio, RawFrame};

pub(super) fn decode_audio_16k(_path: &Path) -> Result<DecodedAudio, MediaError> {
    Err(MediaError::Unsupported(
        "native audio container decoding isn't available on this OS".into(),
    ))
}

pub(super) fn extract_video_frames(
    _path: &Path,
    _max_frames: u32,
    _interval_secs: f32,
    _tile_size: u32,
) -> Result<(u32, Vec<RawFrame>), MediaError> {
    Err(MediaError::Unsupported(
        "native video frame extraction isn't available on this OS".into(),
    ))
}

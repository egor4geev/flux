//! Offline host media decoding and image preparation (API 0.10):
//!
//! - [`decode_audio_16k`]: decodes OGG/Opus, WAV, or MP4/AAC/MOV into 16 kHz mono signed 16-bit
//!   PCM in memory (capped at 15 min) for local speech recognition.
//! - [`video_storyboard`]: extracts evenly-spaced frames from a video into one compact JPEG
//!   collage with timestamp badges (`0:00`, `0:03`, …) in memory.
//! - [`prepare_image`]: decodes and scales down an image into compact JPEG bytes in memory.
//!
//! Every file path must reside inside the plugin's own folders (`plugin-data/<id>` or the plugin
//! directory). Decoding time doesn't count toward the plugin's per-call watchdog.

use crate::host::media as raw;
pub use crate::host::media::{DecodedAudio, PreparedImage, Storyboard, StoryboardOptions};

/// Decodes OGG/Opus, WAV, or native audio/video containers (MP4/AAC, M4A, MOV) into 16 kHz mono
/// signed 16-bit little-endian PCM in memory.
pub fn decode_audio_16k(path: &str) -> Result<DecodedAudio, String> {
    raw::decode_audio_16k(path)
}

/// Extracts frames from a video into a compact JPEG storyboard collage with timestamp badges.
pub fn video_storyboard(path: &str, options: StoryboardOptions) -> Result<Storyboard, String> {
    raw::video_storyboard(path, options)
}

/// Decodes and scales down an image (JPEG/PNG/WebP/GIF) so neither side exceeds `max_dim`.
pub fn prepare_image(path: &str, max_dim: u32, jpeg_quality: u8) -> Result<PreparedImage, String> {
    raw::prepare_image(path, max_dim, jpeg_quality)
}

impl Default for StoryboardOptions {
    fn default() -> Self {
        Self {
            max_frames: 9,
            interval_secs: 2.5,
            tile_size: 320,
            jpeg_quality: 82,
        }
    }
}

//! Offline media extraction for plugins and agent workflows (API 0.10):
//!
//! - [`decode_audio_16k`]: decodes OGG/Opus (via [`crate::voice::source`]) or MP4/AAC/MOV/M4A
//!   (via AVFoundation on macOS, Media Foundation on Windows) into 16 kHz mono signed 16-bit PCM
//!   in memory — ready for local speech recognition without external `ffmpeg` or temp files.
//! - [`video_storyboard`]: extracts evenly-spaced frames from an MP4/MOV video (e.g. a Telegram
//!   video note) via native OS decoders and composites them into one compact JPEG grid with
//!   timestamp badges (`0:00`, `0:03`, …) in memory.
//! - [`prepare_image`]: decodes and scales down a photo into a compact JPEG in memory for vision
//!   agents.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

/// Audio to 16 kHz PCM: the decoded audio and its decoding.
mod audio;
/// A photo made compact for a vision agent.
mod image;
/// A video's storyboard: its options, the frames, the collage.
mod storyboard;

pub use crate::api::{PreparedImage, Storyboard};
pub(crate) use audio::MAX_AUDIO_SAMPLES;
pub use audio::{DecodedAudio, MAX_AUDIO_DURATION_SECS, TARGET_SAMPLE_RATE, decode_audio_16k};
pub use image::prepare_image;
pub(crate) use storyboard::RawFrame;
pub use storyboard::{StoryboardOptions, sample_timestamps_ms, storyboard_grid, video_storyboard};

//! Windows offline extraction via Media Foundation (`IMFSourceReader`):
//! - `decode_audio_16k`: configures `MF_SOURCE_READER_FIRST_AUDIO_STREAM` as 16 kHz mono 16-bit
//!   PCM (`MFAudioFormat_PCM`).
//! - `extract_video_frames`: configures `MF_SOURCE_READER_FIRST_VIDEO_STREAM` with video
//!   processing enabled (`MFVideoFormat_RGB32`) and seeks to each sampled timestamp.
//!
//! Both `mfplat.dll` and `mfreadwrite.dll` are loaded dynamically at run time so Flux keeps
//! working cleanly on Windows N editions without Media Feature Pack.

/// The structs, one per file.
mod structs {
    pub(super) mod com_guard;
    pub(super) mod media_foundation_procs;
}
/// The code: the methods of the type above (named as its file), loading Media Foundation, reading
/// a file through its source reader.
mod implementations {
    mod com_guard;
    pub(super) mod media_foundation_loading;
    pub(super) mod source_reader;
}

use implementations::media_foundation_loading::mf_procs;
pub(super) use implementations::source_reader::{decode_audio_16k, extract_video_frames};
use structs::com_guard::ComGuard;
use structs::media_foundation_procs::{
    FnMfCreateAttributes, FnMfCreateMediaType, FnMfCreateSourceReaderFromUrl, FnMfStartup, MfProcs,
};

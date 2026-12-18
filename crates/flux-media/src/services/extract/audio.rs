//! Audio to 16 kHz mono 16-bit PCM in memory: the decoded audio and how a file becomes it.
//!
//! The types apart from the code: `structs/` holds the type; `implementations/` its methods (named
//! as the type's file) and the decoding.

/// The structs, one per file.
mod structs {
    pub(super) mod decoded_audio;
}
/// The code: the methods of the type above (named as its file) and the decoding.
mod implementations {
    mod decoded_audio;
    pub(super) mod decoding;
}

pub(crate) use implementations::decoding::MAX_AUDIO_SAMPLES;
pub use implementations::decoding::{
    MAX_AUDIO_DURATION_SECS, TARGET_SAMPLE_RATE, decode_audio_16k,
};
pub use structs::decoded_audio::DecodedAudio;

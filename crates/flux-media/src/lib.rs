//! Sound and video for Flux (API 0.5, FluxGram part 4): what a plugin's conversation plays.
//!
//! - [`voice`] — a voice message: OGG/Opus decoded here (libopus), out through the system's sound
//!   (cpal: CoreAudio, WASAPI), streamed — the file isn't decoded whole; faster without the pitch
//!   going up (1.5×, 2×). The sound device is open only while it plays.
//! - [`video`] — a video, a GIF, a round video message: the system's (hardware) decoder —
//!   AVFoundation on macOS, its frames as `CVPixelBuffer`s gpui draws without a copy (`surface`);
//!   Media Foundation on Windows, its frames as pixels. A dropped player lets its decoder go.
//! - [`fxa`] — animations of frames (an animated sticker rendered once by the plugin's helper):
//!   Flux's own file format, a frame read and decompressed at a time.
//! - [`sound`] — one sound at a time: whatever starts playing with sound pauses the one that
//!   played.
//!
//! Nothing here touches gpui or asks for frames: the app asks a playing player for its frame
//! (`VideoPlayer::frame`) as often as the video's rate needs, only while it is on screen, and a
//! player tells it of changes it didn't make (the end, another sound taking over) through
//! `on_change`.

/// Contracts: what the app hands a player and gets back from it, and the errors.
mod api;
/// Data and decisions without I/O: the animation file format, the voice's time stretching.
mod model {
    pub mod fxa;
    pub(crate) mod stretch;
}
/// The outside world: the system's decoders and sound device, frame extraction, the one sound.
mod services {
    pub mod extract;
    pub mod sound;
    pub mod video;
    pub mod voice;
}

pub use api::{MediaError, Playback};
pub use model::fxa;
pub use services::{extract, sound, video, voice};

#[cfg(test)]
mod tests {
    /// The players go where the app keeps them: entities, tasks on other threads.
    #[test]
    fn players_are_send_and_sync() {
        fn check<T: Send + Sync>() {}
        check::<crate::voice::VoicePlayer>();
        check::<crate::video::VideoPlayer>();
    }
}

//! A voice message's player: an OGG/Opus file demuxed (`ogg`) and decoded (libopus) a little
//! ahead of the sound device, out through the system's sound (cpal: CoreAudio, WASAPI) at its
//! volume; a speed above 1× stretches the time, not the pitch (WSOLA tuned for speech,
//! [`stretch`]). The device is
//! open only while it plays; playing takes the sound ([`crate::sound`]), and another sound taking
//! over pauses it.
//!
//! While it plays, a thread of its own decodes ~150 ms ahead of the device (a packet of 20 ms at a
//! time — never the whole file), stretches the sound to the speed, resamples it to the device's
//! rate if that isn't 48 kHz, and wakes ~25 times a second to top the queue up; paused, there is
//! no thread and no device.
//!
//! [`stretch`]: crate::model::stretch

/// The sound device and the queue it plays.
mod output;
/// The player: what the app drives, its thread, its share with the sound device.
mod player;
/// The file: OGG/Opus demuxed and decoded.
pub(crate) mod source;

pub use player::{SPEEDS, VoicePlayer};

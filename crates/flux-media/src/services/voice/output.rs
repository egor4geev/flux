//! The sound device's side: the system's default output (cpal — CoreAudio, WASAPI) at its own
//! rate and format, fed from a short queue the player's thread keeps filled. The device's thread
//! only copies samples out (the voice's one channel into every channel) at the player's volume,
//! fades in at a start and out at a stop (and glides to a new volume) so nothing clicks, and says
//! how far the voice has played.

/// The structs, one per file.
mod structs {
    pub(super) mod chunk;
    pub(super) mod queue;
    pub(super) mod resampler;
    pub(super) mod shared;
    pub(super) mod sound_output;
}
/// The code: the methods of the types above (one file per type, named as the type's file) and the
/// sound device's stream.
mod implementations {
    pub(super) mod device;
    mod resampler;
    mod shared;
    mod sound_output;
}

pub(crate) use implementations::device::available;
use implementations::device::build;
use structs::chunk::Chunk;
use structs::queue::Queue;
pub(crate) use structs::resampler::Resampler;
pub(crate) use structs::shared::Shared;
pub(crate) use structs::sound_output::Output;

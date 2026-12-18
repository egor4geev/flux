//! Windows: Media Foundation's media engine plays the file — `IMFMediaEngine`, the system's whole
//! player (the one behind its HTML video): the file's source, the decoders (the GPU's through
//! the Direct3D 11 device it is given, where the system has them; HEVC through the system's
//! extension), the sound with the picture kept in time, looping, the speed with the pitch kept.
//! A source reader would give the decoded frames only — the clock, the sound and its speed
//! would be ours to build — so the engine it is.
//!
//! The engine runs in frame-server mode: it draws nothing itself. Each player has a thread of
//! its own that, while the video plays (or a paused one's frame is wanted, after it opened and
//! after a seek), asks the engine for a new frame at the video's rate (`OnVideoStreamTick`), has
//! it converted to BGRA into a texture of the video's size (`TransferVideoFrame`, on the GPU),
//! and reads it back into memory: `Frame::Pixels`, one allocation a frame, which the app moves
//! into the image it draws. So the app's thread never waits for the GPU: `frame` only takes what
//! the thread left.
//!
//! The thread is in COM's multithreaded apartment and makes the engine there; the engine is
//! free-threaded, so the app drives it from its own thread, and the engine's threads tell of the
//! metadata, the end, a failure through `IMFMediaEngineNotify`. Media Foundation is loaded and
//! started once per process (`mfplat.dll` looked up at run time: an N edition of Windows without
//! its media features still runs Flux — a video says `Unsupported` and shows its poster). One
//! Direct3D 11 device serves every player (made again if the GPU was reset). A dropped player
//! stops its thread, which shuts the engine down: the decoder, the sound and the textures go.

/// The structs, one per file.
mod structs {
    pub(super) mod engine;
    pub(super) mod gpu;
    pub(super) mod media_foundation;
    pub(super) mod notify;
    pub(super) mod player;
    pub(super) mod shared;
    pub(super) mod state;
    pub(super) mod textures;
}
/// The code: the methods and trait impls of the types above (one file per type, named as the
/// type's file), the player's thread, what the engine reports, what is made once per process.
mod implementations {
    mod engine;
    pub(super) mod engine_reports;
    mod gpu;
    mod media_foundation;
    mod notify;
    pub(super) mod once_per_process;
    pub(super) mod player;
    pub(super) mod player_thread;
    mod shared;
    mod textures;
}

use implementations::engine_reports::{describe, frame_rate};
use implementations::once_per_process::{gpu, media_foundation};
use implementations::player::STILL_WAIT;
use implementations::player_thread::run;
use structs::engine::Engine;
use structs::gpu::Gpu;
use structs::media_foundation::{
    CreateAttributes, CreateDxgiManager, CreateFile, MediaFoundation, Proc, Startup,
};
use structs::notify::{Notify, Notify_Impl};
pub(super) use structs::player::Player;
use structs::shared::Shared;
use structs::state::State;
use structs::textures::Textures;

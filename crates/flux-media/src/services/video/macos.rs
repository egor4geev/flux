//! macOS: AVFoundation plays the file — an `AVPlayer` with an `AVPlayerItem`, its frames pulled
//! from an `AVPlayerItemVideoOutput` as `CVPixelBuffer`s in the format gpui's Metal `surface`
//! draws (`420f`: biplanar Y′CbCr 4:2:0, full range, IOSurface-backed), so a frame goes from the
//! hardware decoder to the screen without a copy. The sound goes out through AVFoundation.
//!
//! AVFoundation's player is main-thread-only: the player is driven on the main thread — a call
//! from elsewhere goes there through the main queue — and its notifications (the end, a
//! failure) come on the main queue. The file's tracks are read off it (`loadValuesAsynchronously`),
//! which tells the app the size and the length. `frame` only asks the output, from any thread.

/// The structs, one per file.
mod structs {
    pub(super) mod av_objects;
    pub(super) mod player;
    pub(super) mod shared;
    pub(super) mod state;
}
/// The code: the methods and trait impls of the types above (one file per type, named as the
/// type's file), the main thread, the small values AVFoundation's calls take.
mod implementations {
    mod av_objects;
    pub(super) mod foundation_values;
    pub(super) mod main_thread;
    mod player;
    mod shared;
}

use implementations::foundation_values::{cf_key, zero};
use implementations::main_thread::run_on_main;
use structs::av_objects::Av;
pub(super) use structs::player::Player;
use structs::shared::Shared;
use structs::state::State;

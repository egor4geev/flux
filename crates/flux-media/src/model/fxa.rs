//! FXA — Flux's file of an animation's frames: an animated sticker (Lottie, a VP9 video) rendered
//! once, at the size it is shown, by the plugin's helper; Flux plays it a frame at a time, reading
//! and decompressing the next one off the window's thread, so only the frames in sight are in
//! memory and playing costs no rendering.
//!
//! The layout, little-endian:
//!
//! | offset | size | what |
//! |---|---|---|
//! | 0 | 4 | `FXA1` |
//! | 4 | 2 | width, pixels |
//! | 6 | 2 | height, pixels |
//! | 8 | 4 | the frames' count, *n* ≥ 1 |
//! | 12 | 4 | a frame's length, microseconds (33 333 — 30 frames a second) |
//! | 16 | 4 | flags: 0 (reserved) |
//! | 20 | 4 × (*n* + 1) | each frame's offset from the file's start, then the end of the last |
//! | … | | the frames: each an LZ4 block (the block format, no size before it) of width × height × 4 bytes — BGRA, straight (not premultiplied) alpha, rows top to bottom |
//!
//! A writer writes the whole file to `<name>.tmp` and renames it, so a reader never sees half of
//! one. The plugin's helper has its own writer of the same layout (`fluxgram-helper`).

/// The structs, one per file.
mod structs {
    pub(super) mod animation;
    pub(super) mod writer;
}
/// The methods of the types above (one file per type, named as the type's file) and the layout's
/// constants, with the reader.
mod implementations {
    pub(super) mod animation;
    mod writer;
}

pub use implementations::animation::MAGIC;
use implementations::animation::{HEADER, MAX_FRAMES};
pub use structs::animation::Animation;
pub use structs::writer::Writer;

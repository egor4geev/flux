//! A video's player: the system's (hardware) decoder plays the file — on macOS AVFoundation
//! (`AVPlayer` with an `AVPlayerItemVideoOutput`, `macos.rs`), its frames `CVPixelBuffer`s that
//! gpui's `surface` draws without a copy; on Windows Media Foundation (`IMFMediaEngine` with a
//! Direct3D 11 device, `windows.rs`), its frames read back as BGRA pixels by a thread of the
//! player's own. The sound goes out through the system's player; unmuted, it takes the sound
//! ([`crate::sound`]). A dropped player lets its decoder go — the app drops the players of videos
//! off screen.
//!
//! On macOS a player is driven on the main thread (AVFoundation's player is main-thread-only):
//! `open` there fails elsewhere, and a call from another thread goes to the main queue. Its
//! notifications come through the main queue, which the app's run loop serves.
//!
//! Drawing a frame (macOS): `Frame::Surface(buffer)` → `gpui::surface(buffer)` sized as the
//! picture is shown (`size`'s aspect ratio), with corner radii from its style (Flux's gpui patch:
//! `.rounded(px(8.))`, `.rounded_full()` for a round message) — they round the picture as drawn,
//! as `img`'s do, so a box of another aspect ratio rounds the letterboxed picture inside it. The
//! buffer is `420f` (biplanar Y′CbCr 4:2:0, full range) — the one format gpui's Metal surface
//! draws. Keep the last frame and draw it every render: `frame` gives a new one only when there
//! is one.
//!
//! Drawing a frame (Windows): `Frame::Pixels` — BGRA, the order gpui's `RenderImage` keeps — moved
//! into an image without a copy (`image::RgbaImage::from_raw(width, height, bgra)`); each frame is
//! a new image, the old one dropped from the atlases (`cx.drop_image`).

#[cfg(target_os = "macos")]
mod macos;
/// No video backend on this system: nothing plays, `open` says `Unsupported`.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
#[allow(dead_code)]
mod unsupported;
#[cfg(target_os = "windows")]
mod windows;

/// The player the app holds and the frames it hands out, over the system's backend.
mod player;

pub use crate::api::VideoOptions;
pub use player::{Frame, VideoPlayer};

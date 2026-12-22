#[cfg(target_os = "macos")]
use crate::services::video::macos as backend;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
use crate::services::video::unsupported as backend;
#[cfg(target_os = "windows")]
use crate::services::video::windows as backend;

/// A video open for playing. Dropping it stops it and lets the decoder go.
pub struct VideoPlayer {
    pub(in crate::services::video::player) inner: backend::Player,
}

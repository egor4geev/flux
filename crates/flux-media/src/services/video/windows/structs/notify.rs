use std::sync::Weak;

use windows::Win32::Media::MediaFoundation::IMFMediaEngineNotify;
use windows_core::implement;

use crate::services::video::windows::Shared;

/// The engine's callback: holds the player's shared part weakly (the engine holds the callback).
#[implement(IMFMediaEngineNotify)]
pub(in crate::services::video::windows) struct Notify {
    pub(in crate::services::video::windows) shared: Weak<Shared>,
}

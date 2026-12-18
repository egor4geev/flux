use crate::services::video::macos::Av;

// SAFETY: the player and the item are only used on the main thread (`Shared::main` checks for it
// and sends the work there otherwise); the video output is safe on any thread, as AVFoundation
// pulls frames from a display link's thread.
unsafe impl Send for Av {}

unsafe impl Sync for Av {}

use crate::services::video::windows::Engine;

// SAFETY: the media engine is free-threaded, as Media Foundation's objects are: the app's thread
// drives it while the player's thread pulls its frames and its own threads call back.
unsafe impl Send for Engine {}

unsafe impl Sync for Engine {}

use std::sync::{Arc, Condvar, Mutex};

use crate::services::video::Frame;
use crate::services::video::windows::{Engine, State};

/// What the player, its thread, the engine's callbacks and [`crate::sound`] share.
pub(in crate::services::video::windows) struct Shared {
    pub(in crate::services::video::windows) engine: Mutex<Option<Engine>>,
    pub(in crate::services::video::windows) state: Mutex<State>,
    /// Wakes the thread: it plays, a paused frame is wanted, the player is dropped.
    pub(in crate::services::video::windows) wake: Condvar,
    /// The newest frame the app hasn't taken.
    pub(in crate::services::video::windows) frame: Mutex<Option<Frame>>,
    pub(in crate::services::video::windows) on_change: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

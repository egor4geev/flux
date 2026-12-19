use std::sync::{Arc, Mutex};

use crate::services::video::macos::{Av, State};

/// What the player, AVFoundation's callbacks and [`crate::sound`] share.
pub(in crate::services::video::macos) struct Shared {
    pub(in crate::services::video::macos) av: Mutex<Option<Arc<Av>>>,
    pub(in crate::services::video::macos) state: Mutex<State>,
    pub(in crate::services::video::macos) on_change: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

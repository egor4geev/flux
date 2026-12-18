use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};

use crate::services::voice::player::Control;
use crate::services::voice::source::Info;

/// What the player, its playing thread and [`crate::sound`] share.
pub(in crate::services::voice::player) struct Shared {
    pub(in crate::services::voice::player) path: PathBuf,
    pub(in crate::services::voice::player) info: Info,
    pub(in crate::services::voice::player) control: Mutex<Control>,
    /// Wakes the playing thread: a pause, a seek, a new speed.
    pub(in crate::services::voice::player) wake: Condvar,
    pub(in crate::services::voice::player) on_change: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

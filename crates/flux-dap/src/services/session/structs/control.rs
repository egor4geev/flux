use std::sync::{Mutex, atomic::AtomicBool};
#[derive(Default)]
pub(in crate::services::session) struct Control {
    pub(in crate::services::session) cancel: AtomicBool,
    pub(in crate::services::session) force: AtomicBool,
    pub(in crate::services::session) processes: Mutex<Vec<(u32, Option<u64>)>>,
    pub(in crate::services::session) actor: std::sync::OnceLock<std::thread::Thread>,
}

//! The stores alive now, each with its usage and its processes.

use std::sync::{Mutex, OnceLock};

use crate::model::memory::Registered;

/// The programs a store started: read when the report asks.
pub(crate) type Pids = Box<dyn Fn() -> Vec<u32> + Send + Sync>;

pub(in crate::model::memory) fn registry() -> &'static Mutex<Vec<(u64, Registered)>> {
    static STORES: OnceLock<Mutex<Vec<(u64, Registered)>>> = OnceLock::new();
    STORES.get_or_init(Default::default)
}

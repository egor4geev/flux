use std::sync::atomic::{AtomicBool, AtomicUsize};

#[derive(Default)]
pub(in crate::services::grep) struct Counters {
    pub(in crate::services::grep) files_searched: AtomicUsize,
    pub(in crate::services::grep) files_matched: AtomicUsize,
    pub(in crate::services::grep) matches: AtomicUsize,
    pub(in crate::services::grep) truncated: AtomicBool,
    pub(in crate::services::grep) cancelled: AtomicBool,
}

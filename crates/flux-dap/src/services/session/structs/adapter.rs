use super::super::Control;
use std::{
    collections::HashMap,
    process::Child,
    sync::{Arc, Mutex, atomic::AtomicBool},
};
pub(in crate::services::session) struct Adapter {
    pub(in crate::services::session) child: Child,
    pub(in crate::services::session) control: Arc<Control>,
    pub(in crate::services::session) tail: Arc<Mutex<String>>,
    pub(in crate::services::session) saved: HashMap<u32, u64>,
    pub(in crate::services::session) released: bool,
    /// What it prints from now on is the program's output.
    pub(in crate::services::session) lent: Arc<AtomicBool>,
}

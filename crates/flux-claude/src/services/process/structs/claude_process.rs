use std::collections::HashMap;
use std::process::Child;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, mpsc};

use futures::channel::oneshot;
use serde_json::Value;

pub(in crate::services::process) type Waiters =
    Arc<Mutex<HashMap<String, oneshot::Sender<Result<Value, String>>>>>;

/// A running `claude`. Dropping it closes stdin and kills the process if it doesn't exit.
pub struct Process {
    pub(in crate::services::process) child: Arc<Mutex<Child>>,
    pub(in crate::services::process) stdin: Mutex<Option<mpsc::Sender<Vec<u8>>>>,
    pub(in crate::services::process) waiters: Waiters,
    pub(in crate::services::process) next_request: AtomicU64,
    pub(in crate::services::process) pid: u32,
    pub(in crate::services::process) log: bool,
}

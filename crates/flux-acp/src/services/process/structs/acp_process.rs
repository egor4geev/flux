use std::collections::HashMap;
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};

use futures::channel::{mpsc, oneshot};
use serde_json::Value;

use crate::services::process::{ProcessEvent, RpcError};

pub(in crate::services::process) type PendingMap =
    HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>;

/// Running ACP agent subprocess with thread-safe JSON-RPC send/request handles.
pub struct AcpProcess {
    pub(in crate::services::process) pid: u32,
    pub(in crate::services::process) stdin: Mutex<Option<std::process::ChildStdin>>,
    pub(in crate::services::process) child: Mutex<Option<Child>>,
    pub(in crate::services::process) pending: Arc<Mutex<PendingMap>>,
    pub(in crate::services::process) next_id: AtomicU64,
    pub(in crate::services::process) closed: AtomicBool,
    /// The event loop's queue, for [`Self::barrier`].
    pub(in crate::services::process) events: mpsc::UnboundedSender<ProcessEvent>,
}

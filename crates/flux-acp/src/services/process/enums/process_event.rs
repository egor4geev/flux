#[cfg(doc)]
use crate::services::process::AcpProcess;

use serde_json::Value;

/// Incoming messages pushed by the ACP agent process.
#[derive(Debug, Clone)]
pub enum ProcessEvent {
    /// Agent → client notification (no `id`), e.g. `session/update`.
    Notification { method: String, params: Value },
    /// Agent → client request (with `id`, which may be a string or number), e.g.
    /// `session/request_permission` or `elicitation/create`.
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    /// The child process exited or closed stdout.
    Exited {
        code: Option<i32>,
        stderr: Vec<String>,
    },
    /// A mark the event loop answers once it has handled everything queued before it
    /// ([`AcpProcess::barrier`]).
    Barrier(std::sync::mpsc::Sender<()>),
}

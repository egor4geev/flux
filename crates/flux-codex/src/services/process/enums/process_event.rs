use serde_json::Value;

/// Incoming messages pushed by `codex app-server`.
#[derive(Debug, Clone)]
pub enum ProcessEvent {
    /// Server -> client notification (has `method`, no `id`).
    Notification { method: String, params: Value },
    /// Server -> client request (has `method` and `id`, where `id` may be `0`, an integer, or a
    /// string).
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
    /// Synchronization mark answered once the event loop has processed everything queued before it.
    Barrier(std::sync::mpsc::Sender<()>),
}

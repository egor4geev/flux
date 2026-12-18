//! JSON-RPC 2.0 over stdio transport for an ACP agent subprocess.
//!
//! Runs on `std::thread` with `futures` channels (no async runtime, matching `flux-claude` and
//! `flux-lsp`). Preserves exact JSON `Value` IDs on agent→client requests because `agy acp` emits
//! string request IDs (`"1"`, `"2"`).

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::{AgentError, ProxyConfig};
use futures::channel::{mpsc, oneshot};
use serde_json::{Value, json};

use crate::services::cli::apply_proxy_env;

/// Maximum stderr lines retained for exit diagnostics.
const MAX_STDERR_LINES: usize = 64;

/// A JSON-RPC error object returned by the agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (code {})", self.message, self.code)
    }
}

impl std::error::Error for RpcError {}

impl RpcError {
    pub fn is_auth_required(&self) -> bool {
        self.code == -32000
            && self
                .message
                .to_ascii_lowercase()
                .contains("authentication required")
    }
}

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

/// Launch parameters for an ACP subprocess.
#[derive(Debug, Clone)]
pub struct SpawnOptions {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub proxy: ProxyConfig,
    pub extra_env: Vec<(String, String)>,
}

type PendingMap = HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>;

/// Running ACP agent subprocess with thread-safe JSON-RPC send/request handles.
pub struct AcpProcess {
    pid: u32,
    stdin: Mutex<Option<std::process::ChildStdin>>,
    child: Mutex<Option<Child>>,
    pending: Arc<Mutex<PendingMap>>,
    next_id: AtomicU64,
    closed: AtomicBool,
    /// The event loop's queue, for [`Self::barrier`].
    events: mpsc::UnboundedSender<ProcessEvent>,
}

impl AcpProcess {
    pub fn spawn(
        options: &SpawnOptions,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<ProcessEvent>), AgentError> {
        let mut command = Command::new(&options.program);
        command
            .args(&options.args)
            .current_dir(&options.cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        apply_proxy_env(&mut command, &options.proxy);
        for (key, value) in &options.extra_env {
            if value.is_empty() && is_proxy_key(key) {
                command.env_remove(key);
            } else {
                command.env(key, value);
            }
        }
        flux_platform::process::Background::background(&mut command);

        let mut child = command
            .spawn()
            .map_err(|err| AgentError::Other(format!("{}: {err}", options.program.display())))?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| AgentError::Other("failed to open ACP stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AgentError::Other("failed to open ACP stdout".into()))?;
        let stderr = child.stderr.take();

        let pending: Arc<Mutex<PendingMap>> = Arc::new(Mutex::new(HashMap::new()));
        let stderr_lines: Arc<Mutex<VecDeque<String>>> =
            Arc::new(Mutex::new(VecDeque::with_capacity(MAX_STDERR_LINES)));
        let (events_tx, events_rx) = mpsc::unbounded();

        let process = Arc::new(Self {
            pid,
            stdin: Mutex::new(Some(stdin)),
            child: Mutex::new(Some(child)),
            pending: pending.clone(),
            next_id: AtomicU64::new(1),
            closed: AtomicBool::new(false),
            events: events_tx.clone(),
        });

        // Drain stderr on its own thread so the child never blocks on a full pipe.
        let stderr_handle = stderr.map(|pipe| {
            let lines = stderr_lines.clone();
            thread::Builder::new()
                .name("acp-stderr".into())
                .spawn(move || {
                    for line in lossy_lines(BufReader::new(pipe)) {
                        let trimmed = line.trim_end().to_string();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let mut guard = lock(&lines);
                        if guard.len() >= MAX_STDERR_LINES {
                            guard.pop_front();
                        }
                        guard.push_back(trimmed);
                    }
                })
                .ok()
        });

        // Read newline-delimited JSON-RPC frames from stdout.
        {
            let process_ref = process.clone();
            let pending = pending.clone();
            let stderr_lines = stderr_lines.clone();
            let events_tx = events_tx.clone();
            thread::Builder::new()
                .name("acp-stdout".into())
                .spawn(move || {
                    for line in lossy_lines(BufReader::new(stdout)) {
                        let line = line.trim();
                        if line.is_empty() || !line.starts_with('{') {
                            continue;
                        }
                        let Ok(value) = serde_json::from_str::<Value>(line) else {
                            continue;
                        };
                        dispatch_incoming(value, &pending, &events_tx);
                    }

                    // Fail any still-pending client requests now that stdout closed.
                    let abandoned: Vec<_> = lock(&pending).drain().collect();
                    for (_, tx) in abandoned {
                        let _ = tx.send(Err(RpcError {
                            code: -32001,
                            message: "ACP process exited before answering".into(),
                            data: None,
                        }));
                    }

                    // Wait for child exit status and stderr drain.
                    let code = process_ref.wait_exit();
                    if let Some(Some(handle)) = stderr_handle {
                        let _ = handle.join();
                    }
                    let stderr: Vec<String> = lock(&stderr_lines).iter().cloned().collect();
                    let _ = events_tx.unbounded_send(ProcessEvent::Exited { code, stderr });
                })
                .map_err(AgentError::Io)?;
        }

        Ok((process, events_rx))
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Sends a JSON-RPC request and returns `(request_id, response_receiver)`.
    pub fn request(
        &self,
        method: &str,
        params: Value,
    ) -> Result<(u64, oneshot::Receiver<Result<Value, RpcError>>), AgentError> {
        let id = self.next_request_id();
        self.request_with_id(id, method, params).map(|rx| (id, rx))
    }

    /// Waits until the event loop has handled every event queued before this call, at most
    /// `timeout`; `false` when it didn't answer (no loop, or a slow one). A response skips the
    /// loop — its waiter gets it straight from the reader — while the notifications the agent sent
    /// before it are still queued there: `agy` streams a turn's last text right before it answers
    /// `session/prompt`, and the turn mustn't end before that text is in.
    pub fn barrier(&self, timeout: Duration) -> bool {
        let (done, handled) = std::sync::mpsc::channel();
        if self
            .events
            .unbounded_send(ProcessEvent::Barrier(done))
            .is_err()
        {
            return false;
        }
        handled.recv_timeout(timeout).is_ok()
    }

    /// A fresh request id, for a caller that records the request before it goes out
    /// ([`Self::request_with_id`]): the reply can come before `request` would return.
    pub fn next_request_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Sends a JSON-RPC request under `id` ([`Self::next_request_id`]) and returns the receiver of
    /// its response.
    pub fn request_with_id(
        &self,
        id: u64,
        method: &str,
        params: Value,
    ) -> Result<oneshot::Receiver<Result<Value, RpcError>>, AgentError> {
        let (tx, rx) = oneshot::channel();
        lock(&self.pending).insert(id, tx);
        let frame = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        if let Err(err) = self.write_json(&frame) {
            lock(&self.pending).remove(&id);
            return Err(err);
        }
        Ok(rx)
    }

    /// Sends a JSON-RPC request and waits synchronously up to `timeout`.
    pub fn request_sync(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Result<Value, RpcError>, AgentError> {
        let (id, rx) = self.request(method, params)?;
        match recv_with_timeout(rx, timeout) {
            Some(Ok(res)) => Ok(res),
            Some(Err(_)) => Err(AgentError::Protocol(format!(
                "ACP process closed while waiting for {method}"
            ))),
            None => {
                lock(&self.pending).remove(&id);
                Err(AgentError::Timeout(format!(
                    "ACP {method} timed out after {} s",
                    timeout.as_secs()
                )))
            }
        }
    }

    /// Sends a JSON-RPC notification (no `id`).
    pub fn notify(&self, method: &str, params: Value) -> Result<(), AgentError> {
        self.write_json(&json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }))
    }

    /// Sends a JSON-RPC success response to an agent→client request, preserving `id` verbatim.
    pub fn respond(&self, id: &Value, result: Value) -> Result<(), AgentError> {
        self.write_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result,
        }))
    }

    /// Sends a JSON-RPC error response to an agent→client request, preserving `id` verbatim.
    pub fn respond_error(&self, id: &Value, code: i64, message: &str) -> Result<(), AgentError> {
        self.write_json(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message },
        }))
    }

    /// Gracefully closes stdin and kills the child if it does not exit promptly.
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        // Dropping stdin signals EOF to the ACP server — unless a write holds it, stuck on a full
        // pipe the server doesn't read: then the kill below ends the write as well.
        match self.stdin.try_lock() {
            Ok(mut stdin) => drop(stdin.take()),
            Err(std::sync::TryLockError::Poisoned(stdin)) => drop(stdin.into_inner().take()),
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        // Give the server a brief moment to exit cleanly before terminating.
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let mut guard = lock(&self.child);
            match guard.as_mut() {
                Some(child) => match child.try_wait() {
                    Ok(Some(_)) => {
                        *guard = None;
                        break;
                    }
                    Ok(None) if Instant::now() < deadline => {
                        drop(guard);
                        thread::sleep(Duration::from_millis(20));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        *guard = None;
                        break;
                    }
                },
                None => break,
            }
        }
        lock(&self.stdin).take();
    }

    /// Immediately kills the subprocess (used by country guard blocks and cancellation). The child
    /// goes first: a write stuck on a full pipe holds stdin's lock until the child is gone.
    pub fn kill(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(mut child) = lock(&self.child).take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        lock(&self.stdin).take();
    }

    /// Waits for the child's exit (stdout closed) without holding its lock, so that `kill()` and
    /// `close()` can still end a child that closed stdout but runs on; `None` — they took it.
    fn wait_exit(&self) -> Option<i32> {
        loop {
            {
                let mut guard = lock(&self.child);
                match guard.as_mut()?.try_wait() {
                    Ok(Some(status)) => {
                        *guard = None;
                        return status.code();
                    }
                    Ok(None) => {}
                    Err(_) => {
                        *guard = None;
                        return None;
                    }
                }
            }
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn write_json(&self, value: &Value) -> Result<(), AgentError> {
        let mut line = serde_json::to_string(value)
            .map_err(|err| AgentError::Protocol(format!("serialize JSON-RPC: {err}")))?;
        line.push('\n');
        let mut guard = lock(&self.stdin);
        let Some(stdin) = guard.as_mut() else {
            return Err(AgentError::Protocol("ACP stdin is closed".into()));
        };
        stdin.write_all(line.as_bytes()).map_err(AgentError::Io)?;
        stdin.flush().map_err(AgentError::Io)?;
        Ok(())
    }
}

impl Drop for AcpProcess {
    fn drop(&mut self) {
        self.kill();
    }
}

fn dispatch_incoming(
    value: Value,
    pending: &Arc<Mutex<PendingMap>>,
    events_tx: &mpsc::UnboundedSender<ProcessEvent>,
) {
    let has_method = value.get("method").and_then(Value::as_str).is_some();
    let has_id = value.get("id").is_some_and(|id| !id.is_null());

    if has_method {
        let method = value["method"].as_str().unwrap_or_default().to_string();
        let params = value.get("params").cloned().unwrap_or(Value::Null);
        if has_id {
            let id = value["id"].clone();
            let _ = events_tx.unbounded_send(ProcessEvent::Request { id, method, params });
        } else {
            let _ = events_tx.unbounded_send(ProcessEvent::Notification { method, params });
        }
        return;
    }

    // Response to a client→agent request.
    if let Some(id) = value.get("id").and_then(Value::as_u64)
        && let Some(tx) = lock(pending).remove(&id)
    {
        if let Some(err) = value.get("error").filter(|v| !v.is_null()) {
            let rpc_err = RpcError {
                code: err["code"].as_i64().unwrap_or(-32000),
                message: err["message"]
                    .as_str()
                    .unwrap_or("Unknown ACP error")
                    .to_string(),
                data: err.get("data").cloned(),
            };
            let _ = tx.send(Err(rpc_err));
        } else {
            let result = value.get("result").cloned().unwrap_or(Value::Null);
            let _ = tx.send(Ok(result));
        }
    }
}

pub(crate) fn recv_with_timeout<T>(
    mut rx: oneshot::Receiver<T>,
    timeout: Duration,
) -> Option<Result<T, oneshot::Canceled>> {
    let deadline = Instant::now() + timeout;
    loop {
        match rx.try_recv() {
            Ok(Some(value)) => return Some(Ok(value)),
            Ok(None) => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(Duration::from_millis(15));
            }
            Err(_) => return Some(Err(oneshot::Canceled)),
        }
    }
}

fn is_proxy_key(key: &str) -> bool {
    matches!(
        key,
        "HTTPS_PROXY" | "https_proxy" | "HTTP_PROXY" | "http_proxy" | "ALL_PROXY" | "all_proxy"
    )
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

/// A pipe's lines until it closes. Bytes that aren't UTF-8 read as U+FFFD rather than end the
/// reading: a reader that stops leaves the child blocked on a full pipe.
fn lossy_lines(mut reader: impl BufRead) -> impl Iterator<Item = String> {
    let mut line = Vec::new();
    std::iter::from_fn(move || {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => None,
            Ok(_) => Some(String::from_utf8_lossy(&line).into_owned()),
        }
    })
}

/// Ensures `cwd` is an existing directory before passing it to `Command::current_dir`.
pub(crate) fn safe_cwd(cwd: &Path) -> PathBuf {
    if cwd.is_dir() {
        cwd.to_path_buf()
    } else {
        flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_that_isnt_utf8_doesnt_end_the_reading() {
        let pipe: &[u8] = b"{\"a\":1}\n\xff\xfe broken\nlast";
        let lines: Vec<String> = lossy_lines(pipe).collect();
        assert_eq!(lines, ["{\"a\":1}\n", "\u{fffd}\u{fffd} broken\n", "last"]);
    }

    #[test]
    fn rpc_error_detects_auth_required() {
        let err = RpcError {
            code: -32000,
            message: "Authentication required".into(),
            data: None,
        };
        assert!(err.is_auth_required());
        let other = RpcError {
            code: -32602,
            message: "Unknown model ID".into(),
            data: None,
        };
        assert!(!other.is_auth_required());
    }
}

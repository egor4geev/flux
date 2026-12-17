//! Line-delimited JSON-RPC transport over stdio for `codex app-server --stdio`.
//!
//! Runs on `std::thread` with `futures` channels (no async runtime, per ADR-019 and ADR-046).
//! Outbound frames omit `"jsonrpc"` and `Content-Length` headers, matching the observed wire
//! contract (`PROTOCOL.md`). Server requests are distinguished from responses by the presence of
//! `"method"`, and exact JSON request IDs (including `0`) are preserved verbatim.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::{AgentError, ProxyConfig};
use futures::channel::{mpsc, oneshot};
use serde_json::{Value, json};

use crate::cli::{apply_proxy_env, is_proxy_key};

/// Maximum stderr lines retained for exit diagnostics.
const MAX_STDERR_LINES: usize = 64;

/// The app-servers this Flux runs, to end with it ([`end_all`]).
static LIVE: Mutex<Vec<Weak<AppServerProcess>>> = Mutex::new(Vec::new());

/// Ends every app-server still running, with whatever each started (Flux is quitting). Without it
/// they'd close on their own once Flux's end of the pipe goes — but the processes they started in
/// the meantime (the plugin catalog's `git fetch`) would outlive them, and macOS keeps an app "open"
/// while a process it started runs.
pub fn end_all() {
    let live: Vec<Arc<AppServerProcess>> = lock(&LIVE)
        .drain(..)
        .filter_map(|process| process.upgrade())
        .collect();
    for process in live {
        process.kill();
    }
}

/// A JSON-RPC error object returned by `codex app-server`.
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
        let lower = self.message.to_ascii_lowercase();
        lower.contains("authentication required")
            || lower.contains("not logged in")
            || lower.contains("unauthorized")
    }
}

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

/// Launch parameters for a `codex app-server --stdio` subprocess.
#[derive(Debug, Clone)]
pub struct SpawnOptions {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub proxy: ProxyConfig,
    pub extra_env: Vec<(String, String)>,
}

type PendingMap = HashMap<u64, oneshot::Sender<Result<Value, RpcError>>>;

/// Running `codex app-server --stdio` subprocess with thread-safe JSON-RPC handles.
pub struct AppServerProcess {
    pid: u32,
    stdin: Mutex<Option<std::process::ChildStdin>>,
    child: Mutex<Option<Child>>,
    pending: Arc<Mutex<PendingMap>>,
    next_id: AtomicU64,
    closed: AtomicBool,
    events: mpsc::UnboundedSender<ProcessEvent>,
}

impl AppServerProcess {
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

        // A process group of its own: closing the session ends what the app-server started too
        // (`git` of its plugin catalog sync runs in its group and would outlive it).
        let mut child = flux_platform::process::spawn_process_group(&mut command)
            .map_err(|err| AgentError::Other(format!("{}: {err}", options.program.display())))?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| AgentError::Other("failed to open Codex app-server stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AgentError::Other("failed to open Codex app-server stdout".into()))?;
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
                .name("codex-stderr".into())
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

        // Read newline-delimited JSON objects from stdout.
        {
            let process_ref = process.clone();
            let pending = pending.clone();
            let stderr_lines = stderr_lines.clone();
            let events_tx = events_tx.clone();
            thread::Builder::new()
                .name("codex-stdout".into())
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
                            message: "Codex app-server exited before answering".into(),
                            data: None,
                        }));
                    }

                    let code = process_ref.wait_exit();
                    if let Some(Some(handle)) = stderr_handle {
                        let _ = handle.join();
                    }
                    let stderr: Vec<String> = lock(&stderr_lines).iter().cloned().collect();
                    let _ = events_tx.unbounded_send(ProcessEvent::Exited { code, stderr });
                })
                .map_err(AgentError::Io)?;
        }

        {
            let mut live = lock(&LIVE);
            live.retain(|process| process.strong_count() > 0);
            live.push(Arc::downgrade(&process));
        }
        Ok((process, events_rx))
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn next_request_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Sends a request and returns `(request_id, response_receiver)`.
    pub fn request(
        &self,
        method: &str,
        params: Value,
    ) -> Result<(u64, oneshot::Receiver<Result<Value, RpcError>>), AgentError> {
        let id = self.next_request_id();
        self.request_with_id(id, method, params).map(|rx| (id, rx))
    }

    /// Sends a request under `id` and returns the receiver of its response.
    pub fn request_with_id(
        &self,
        id: u64,
        method: &str,
        params: Value,
    ) -> Result<oneshot::Receiver<Result<Value, RpcError>>, AgentError> {
        let (tx, rx) = oneshot::channel();
        lock(&self.pending).insert(id, tx);
        let frame = if params.is_null() {
            json!({ "id": id, "method": method })
        } else {
            json!({ "id": id, "method": method, "params": params })
        };
        if let Err(err) = self.write_json(&frame) {
            lock(&self.pending).remove(&id);
            return Err(err);
        }
        Ok(rx)
    }

    /// Sends a request and waits synchronously up to `timeout`.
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
                "Codex app-server closed while waiting for {method}"
            ))),
            None => {
                lock(&self.pending).remove(&id);
                Err(AgentError::Timeout(format!(
                    "Codex {method} timed out after {} s",
                    timeout.as_secs()
                )))
            }
        }
    }

    /// Sends a client notification (no `id`). Omits `"params"` when `params` is `Value::Null`.
    pub fn notify(&self, method: &str, params: Value) -> Result<(), AgentError> {
        let frame = if params.is_null() {
            json!({ "method": method })
        } else {
            json!({ "method": method, "params": params })
        };
        self.write_json(&frame)
    }

    /// Sends a success response to a server request, preserving `id` verbatim (including `0`).
    pub fn respond(&self, id: &Value, result: Value) -> Result<(), AgentError> {
        self.write_json(&json!({
            "id": id,
            "result": result,
        }))
    }

    /// Sends an error response to a server request, preserving `id` verbatim.
    pub fn respond_error(&self, id: &Value, code: i64, message: &str) -> Result<(), AgentError> {
        self.write_json(&json!({
            "id": id,
            "error": { "code": code, "message": message },
        }))
    }

    /// Waits until the event loop has handled every event queued before this call, up to `timeout`.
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

    /// Gracefully closes stdin and kills the child if it does not exit promptly.
    pub fn close(&self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        match self.stdin.try_lock() {
            Ok(mut stdin) => drop(stdin.take()),
            Err(std::sync::TryLockError::Poisoned(stdin)) => drop(stdin.into_inner().take()),
            Err(std::sync::TryLockError::WouldBlock) => {}
        }
        let deadline = Instant::now() + Duration::from_millis(500);
        loop {
            let mut guard = lock(&self.child);
            match guard.as_mut() {
                Some(child) => match child.try_wait() {
                    Ok(Some(_)) => {
                        // It ended by itself; what it started in its group goes too.
                        #[cfg(unix)]
                        let _ = flux_platform::process::kill_process_group(child);
                        *guard = None;
                        break;
                    }
                    Ok(None) if Instant::now() < deadline => {
                        drop(guard);
                        thread::sleep(Duration::from_millis(20));
                    }
                    _ => {
                        let _ = flux_platform::process::kill_process_group(child);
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

    /// Immediately terminates the subprocess. Kills the child first so a write stuck on a full
    /// pipe releases the stdin lock instead of deadlocking.
    pub fn kill(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(mut child) = lock(&self.child).take() {
            let _ = flux_platform::process::kill_process_group(&mut child);
            let _ = child.wait();
        }
        lock(&self.stdin).take();
    }

    fn wait_exit(&self) -> Option<i32> {
        loop {
            {
                let mut guard = lock(&self.child);
                let child = guard.as_mut()?;
                match child.try_wait() {
                    Ok(Some(status)) => {
                        // Exited or crashed: nothing it started in its group may stay behind.
                        #[cfg(unix)]
                        let _ = flux_platform::process::kill_process_group(child);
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
            .map_err(|err| AgentError::Protocol(format!("serialize Codex JSON-RPC: {err}")))?;
        line.push('\n');
        let mut guard = lock(&self.stdin);
        let Some(stdin) = guard.as_mut() else {
            return Err(AgentError::Protocol(
                "Codex app-server stdin is closed".into(),
            ));
        };
        stdin.write_all(line.as_bytes()).map_err(AgentError::Io)?;
        stdin.flush().map_err(AgentError::Io)?;
        Ok(())
    }
}

impl Drop for AppServerProcess {
    fn drop(&mut self) {
        self.kill();
    }
}

pub(crate) fn dispatch_incoming(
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

    // Response to a client -> server request.
    if let Some(id) = value.get("id").and_then(Value::as_u64)
        && let Some(tx) = lock(pending).remove(&id)
    {
        if let Some(err) = value.get("error").filter(|v| !v.is_null()) {
            let rpc_err = RpcError {
                code: err["code"].as_i64().unwrap_or(-32000),
                message: err["message"]
                    .as_str()
                    .unwrap_or("Unknown Codex app-server error")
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

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

/// Reads lines from a pipe until EOF without failing on non-UTF-8 bytes.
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

    /// An app-server stand-in that starts a long child in its group (as Codex starts `git fetch`),
    /// writes the child's pid and waits on stdin.
    #[cfg(unix)]
    fn spawn_with_grandchild(dir: &Path) -> (Arc<AppServerProcess>, u32) {
        let pid_file = dir.join("child.pid");
        let script = format!(
            "sleep 30 & echo $! > '{}'; cat >/dev/null",
            pid_file.display()
        );
        let (process, _events) = AppServerProcess::spawn(&SpawnOptions {
            program: PathBuf::from("/bin/sh"),
            args: vec!["-c".into(), script],
            cwd: dir.to_path_buf(),
            proxy: ProxyConfig::default(),
            extra_env: Vec::new(),
        })
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let child = loop {
            if let Some(pid) = std::fs::read_to_string(&pid_file)
                .ok()
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                break pid;
            }
            assert!(
                Instant::now() < deadline,
                "the stand-in didn't start its child"
            );
            thread::sleep(Duration::from_millis(20));
        };
        (process, child)
    }

    #[cfg(unix)]
    fn gone_within(pid: u32, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while flux_platform::process::alive(pid) {
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(20));
        }
        true
    }

    #[cfg(unix)]
    #[test]
    fn closing_ends_what_the_app_server_started_in_its_group() {
        let dir = tempfile::tempdir().unwrap();
        let (process, grandchild) = spawn_with_grandchild(dir.path());
        process.close();
        assert!(gone_within(grandchild, Duration::from_secs(3)));
    }

    #[cfg(unix)]
    #[test]
    fn ending_all_on_quit_kills_every_live_app_server_group() {
        let dir = tempfile::tempdir().unwrap();
        let (_process, grandchild) = spawn_with_grandchild(dir.path());
        end_all();
        assert!(gone_within(grandchild, Duration::from_secs(3)));
    }

    #[test]
    fn non_utf8_line_does_not_abort_reader() {
        let pipe: &[u8] = b"{\"ok\":1}\n\xff\xfe invalid\n{\"ok\":2}\n";
        let lines: Vec<String> = lossy_lines(pipe).collect();
        assert_eq!(
            lines,
            ["{\"ok\":1}\n", "\u{fffd}\u{fffd} invalid\n", "{\"ok\":2}\n"]
        );
    }

    #[test]
    fn dispatches_server_request_with_zero_id_independently_of_client_ids() {
        let pending: Arc<Mutex<PendingMap>> = Arc::new(Mutex::new(HashMap::new()));
        let (tx_reply, mut rx_reply) = oneshot::channel();
        lock(&pending).insert(1, tx_reply);
        let (events_tx, mut events_rx) = mpsc::unbounded();

        // Server request with id=0.
        dispatch_incoming(
            json!({"id": 0, "method": "item/fileChange/requestApproval", "params": {"itemId": "i1"}}),
            &pending,
            &events_tx,
        );
        // Server request with id=1 (same numeric value as pending client request!).
        dispatch_incoming(
            json!({"id": 1, "method": "item/commandExecution/requestApproval", "params": {"itemId": "i2"}}),
            &pending,
            &events_tx,
        );
        // Notification without id.
        dispatch_incoming(
            json!({"method": "turn/started", "params": {"threadId": "t1"}}),
            &pending,
            &events_tx,
        );
        // Response to client request id=1.
        dispatch_incoming(
            json!({"id": 1, "result": {"ok": true}}),
            &pending,
            &events_tx,
        );

        let first = events_rx.try_recv().unwrap();
        assert!(matches!(
            first,
            ProcessEvent::Request { id, ref method, .. } if id == json!(0) && method == "item/fileChange/requestApproval"
        ));
        let second = events_rx.try_recv().unwrap();
        assert!(matches!(
            second,
            ProcessEvent::Request { id, ref method, .. } if id == json!(1) && method == "item/commandExecution/requestApproval"
        ));
        let third = events_rx.try_recv().unwrap();
        assert!(matches!(
            third,
            ProcessEvent::Notification { ref method, .. } if method == "turn/started"
        ));
        let reply = rx_reply.try_recv().unwrap().unwrap().unwrap();
        assert_eq!(reply["ok"], true);
    }

    #[test]
    fn rpc_error_detects_auth_required() {
        let err = RpcError {
            code: -32600,
            message: "codex account authentication required to read rate limits".into(),
            data: None,
        };
        assert!(err.is_auth_required());
        let other = RpcError {
            code: -32600,
            message: "thread not loaded: abc".into(),
            data: None,
        };
        assert!(!other.is_auth_required());
    }
}

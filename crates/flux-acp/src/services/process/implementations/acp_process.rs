use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::AgentError;
use futures::channel::{mpsc, oneshot};
use serde_json::{Value, json};

use crate::services::cli::apply_proxy_env;
use crate::services::process::{
    AcpProcess, PendingMap, ProcessEvent, RpcError, SpawnOptions, dispatch_incoming, is_proxy_key,
    lock, lossy_lines, recv_with_timeout,
};

/// Maximum stderr lines retained for exit diagnostics.
const MAX_STDERR_LINES: usize = 64;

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

        let mut child = flux_platform::process::spawn_process_group(&mut command)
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

    /// Immediately kills the subprocess (used by country guard blocks and cancellation). The child
    /// goes first: a write stuck on a full pipe holds stdin's lock until the child is gone.
    pub fn kill(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(mut child) = lock(&self.child).take() {
            let _ = flux_platform::process::kill_process_group(&mut child);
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

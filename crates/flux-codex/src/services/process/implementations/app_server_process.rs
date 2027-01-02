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

use crate::cli::{apply_proxy_env, is_proxy_key};
use crate::services::process::{
    AppServerProcess, LIVE, PendingMap, ProcessEvent, RpcError, SpawnOptions, dispatch_incoming,
    lock, lossy_lines, recv_with_timeout,
};

/// Maximum stderr lines retained for exit diagnostics.
const MAX_STDERR_LINES: usize = 64;

impl AppServerProcess {
    pub fn spawn(
        options: &SpawnOptions,
    ) -> Result<(Arc<Self>, mpsc::UnboundedReceiver<ProcessEvent>), AgentError> {
        let (args, gateway_key) = crate::gateway::prepare_launch(&options.args)?;
        let mut command = Command::new(&options.program);
        command
            .args(&args)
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
        if let Some(key) = gateway_key {
            command.env(crate::gateway::key_env(), key);
        } else {
            command.env_remove(crate::gateway::key_env());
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::services::process::end_all;
    use flux_agent::ProxyConfig;
    use std::path::{Path, PathBuf};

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
}

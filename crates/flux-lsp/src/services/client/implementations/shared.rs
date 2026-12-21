use std::io::BufReader;
use std::process::ChildStdout;
use std::sync::atomic::Ordering;
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use lsp_types::{
    InitializeResult, LogMessageParams, ProgressParams, ProgressParamsValue, ShowMessageParams,
};
use serde_json::{Value, json};

use crate::api::{Health, ServerEvent};
use crate::config;
use crate::output::LogSource;
use crate::services::client::{
    ApplyEdit, Callback, Phase, Reply, RequestError, ServerStatus, Shared, State, abbreviate,
    notification, progress_event, truncate,
};
use crate::services::transport;
use crate::services::watch::{self, Watchers};

/// How long `shutdown` waits for the server's answer, and then for the process to exit.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

const EXIT_TIMEOUT: Duration = Duration::from_secs(1);

/// JSON-RPC: the method is not known.
const METHOD_NOT_FOUND: i64 = -32601;

impl Shared {
    pub(in crate::services::client) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(in crate::services::client) fn watchers(&self) -> MutexGuard<'_, Watchers> {
        self.watchers.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(in crate::services::client) fn write(&self, message: &Value) {
        let body = serde_json::to_vec(message).expect("JSON values serialize");
        if self.log {
            eprintln!("[lsp {}] --> {}", self.name, abbreviate(&body));
        }
        let _ = self.writer.send(transport::frame(&body));
    }

    fn emit(&self, event: ServerEvent) {
        let _ = self.events.unbounded_send(event);
    }

    /// Registers the callback and sends the request if the server is ready, or in the `also`
    /// phase (`Starting` for `initialize`, `Stopping` for `shutdown`; `Ready` for the rest);
    /// otherwise calls the callback with the reason right away. The id if sent.
    pub(in crate::services::client) fn send_request(
        &self,
        method: &str,
        params: Value,
        callback: Callback,
        also: Phase,
    ) -> Option<i64> {
        let mut state = self.state();
        let refused = match state.phase {
            Phase::Ready => None,
            phase if phase == also && phase != Phase::Exited => None,
            Phase::Starting => Some(RequestError::NotReady),
            Phase::Stopping | Phase::Exited => Some(RequestError::Exited),
        };
        if let Some(error) = refused {
            drop(state);
            callback(Err(error));
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        state.pending.insert(id, callback);
        let mut message = json!({ "jsonrpc": "2.0", "id": id, "method": method });
        if !params.is_null() {
            message["params"] = params;
        }
        // Under the lock: requests and notifications reach the writer in call order.
        self.write(&message);
        Some(id)
    }

    pub(in crate::services::client) fn notify(&self, method: &str, params: Value) {
        let message = notification(method, params);
        let mut state = self.state();
        match state.phase {
            Phase::Starting => {
                let body = serde_json::to_vec(&message).expect("JSON values serialize");
                state.queued.push(body);
            }
            Phase::Ready => self.write(&message),
            Phase::Stopping | Phase::Exited => {}
        }
    }

    /// The answer to `initialize`: on success, `initialized` goes out before the queued
    /// notifications, and then [`ServerEvent::Initialized`].
    pub(in crate::services::client) fn initialize_answered(
        &self,
        result: Result<Value, RequestError>,
    ) {
        let reason = match result {
            Ok(value) => match serde_json::from_value::<InitializeResult>(value) {
                Ok(init) => {
                    let mut state = self.state();
                    if state.phase != Phase::Starting {
                        return;
                    }
                    state.capabilities = Some(Arc::new(init.capabilities));
                    self.write(&notification("initialized", json!({})));
                    for body in std::mem::take(&mut state.queued) {
                        if self.log {
                            eprintln!("[lsp {}] --> {}", self.name, abbreviate(&body));
                        }
                        let _ = self.writer.send(transport::frame(&body));
                    }
                    state.phase = Phase::Ready;
                    drop(state);
                    self.emit(ServerEvent::Initialized);
                    return;
                }
                Err(err) => format!("unexpected initialize response: {err}"),
            },
            Err(RequestError::Server { message, .. }) => format!("initialize failed: {message}"),
            // The process is gone: the reader reports why.
            Err(_) => return,
        };
        self.state().failure = Some(reason);
        self.kill();
    }

    /// The reader thread: until stdout ends.
    pub(in crate::services::client) fn read(self: Arc<Self>, stdout: ChildStdout) {
        let mut reader = BufReader::new(stdout);
        loop {
            match transport::read_message(&mut reader) {
                Ok(Some(body)) => self.dispatch(&body),
                Ok(None) => break,
                Err(err) => {
                    if self.log {
                        eprintln!("[lsp {}] read error: {err}", self.name);
                    }
                    break;
                }
            }
        }
        self.exited();
    }

    fn dispatch(&self, body: &[u8]) {
        if self.log {
            eprintln!("[lsp {}] <-- {}", self.name, abbreviate(body));
        }
        let Ok(mut message) = serde_json::from_slice::<Value>(body) else {
            eprintln!("flux-lsp: {} sent invalid JSON", self.name);
            return;
        };
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let id = message.get_mut("id").map(Value::take);
        let params = message.get_mut("params").map_or(Value::Null, Value::take);
        match (method, id) {
            (Some(method), Some(id)) => self.answer(id, &method, params),
            (Some(method), None) => self.notification(&method, params),
            (None, Some(id)) => {
                let result = match message.get_mut("error") {
                    Some(error) => Err(RequestError::Server {
                        code: error.get("code").and_then(Value::as_i64).unwrap_or(0),
                        message: error
                            .get("message")
                            .and_then(Value::as_str)
                            .unwrap_or("error")
                            .to_owned(),
                        data: error.get_mut("data").map(Value::take),
                    }),
                    None => Ok(message.get_mut("result").map_or(Value::Null, Value::take)),
                };
                let id = match id {
                    Value::Number(n) => n.as_i64(),
                    Value::String(s) => s.parse().ok(),
                    _ => None,
                };
                let callback = id.and_then(|id| self.state().pending.remove(&id));
                if let Some(callback) = callback {
                    callback(result);
                }
            }
            (None, None) => {}
        }
    }

    fn notification(&self, method: &str, params: Value) {
        match method {
            "textDocument/publishDiagnostics" => {
                if let Ok(params) = serde_json::from_value(params) {
                    self.emit(ServerEvent::Diagnostics(params));
                }
            }
            "$/progress" => {
                // Only work done progress: partial results are never asked for.
                if let Ok(ProgressParams {
                    token,
                    value: ProgressParamsValue::WorkDone(progress),
                }) = serde_json::from_value(params)
                {
                    self.emit(progress_event(token, progress));
                }
            }
            "window/showMessage" => {
                if let Ok(ShowMessageParams { typ, message }) = serde_json::from_value(params) {
                    self.output.push(LogSource::Message(typ), &message);
                    self.emit(ServerEvent::Message {
                        kind: typ,
                        text: message,
                    });
                }
            }
            "window/logMessage" => {
                if let Ok(LogMessageParams { typ, message }) = serde_json::from_value(params) {
                    self.output.push(LogSource::Message(typ), &message);
                }
            }
            "experimental/serverStatus" => {
                if let Some(status) = ServerStatus::from_params(&params) {
                    let health = match status.health {
                        Health::Ok => "ok",
                        Health::Warning => "warning",
                        Health::Error => "error",
                    };
                    let busy = if status.quiescent { "" } else { ", busy" };
                    let message = status.message.as_deref().unwrap_or_default();
                    let line = format!("status: {health}{busy} {message}");
                    self.output.push(LogSource::Flux, line.trim_end());
                    self.emit(ServerEvent::Status(status));
                }
            }
            _ => {}
        }
    }

    /// `client/registerCapability`: watchers of files are kept (other registrations are
    /// accepted and ignored — we don't offer dynamic registration of anything else).
    fn register(&self, params: &Value) {
        let registrations = params["registrations"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let mut changed = false;
        for registration in registrations {
            let (Some(id), Some(watch::METHOD)) =
                (registration["id"].as_str(), registration["method"].as_str())
            else {
                continue;
            };
            let options = registration
                .get("registerOptions")
                .cloned()
                .unwrap_or(Value::Null);
            changed |= self.watchers().register(id, options);
        }
        if changed {
            self.emit(ServerEvent::WatchersChanged);
        }
    }

    /// `client/unregisterCapability` (the spec spells the list "unregisterations").
    fn unregister(&self, params: &Value) {
        let list = params
            .get("unregisterations")
            .or_else(|| params.get("unregistrations"))
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        let mut changed = false;
        for item in list {
            if item["method"].as_str() == Some(watch::METHOD)
                && let Some(id) = item["id"].as_str()
            {
                changed |= self.watchers().unregister(id);
            }
        }
        if changed {
            self.emit(ServerEvent::WatchersChanged);
        }
    }

    /// Answers a request from the server.
    fn answer(&self, id: Value, method: &str, params: Value) {
        let result = match method {
            // Each item asks for a section of the settings; `null` — the server's default.
            "workspace/configuration" => {
                let items = params["items"].as_array().map_or(&[][..], Vec::as_slice);
                let settings = self.settings.lock().unwrap().clone();
                let answers = items
                    .iter()
                    .map(|item| config::settings_section(&settings, item["section"].as_str()))
                    .collect();
                Ok(Value::Array(answers))
            }
            "workspace/workspaceFolders" => Ok(json!([
                { "uri": self.root_uri, "name": self.root_name }
            ])),
            "client/registerCapability" => {
                self.register(&params);
                Ok(Value::Null)
            }
            "client/unregisterCapability" => {
                self.unregister(&params);
                Ok(Value::Null)
            }
            "window/workDoneProgress/create" => Ok(Value::Null),
            // The window applies it (open documents are its editors) and answers later.
            "workspace/applyEdit" => match serde_json::from_value(params) {
                Ok(params) => {
                    let reply = Arc::new(Reply {
                        id,
                        name: self.name.clone(),
                        log: self.log,
                        writer: Mutex::new(Some(self.writer.clone())),
                    });
                    self.emit(ServerEvent::ApplyEdit(ApplyEdit { params, reply }));
                    return;
                }
                Err(err) => Err(format!("invalid workspace/applyEdit: {err}")),
            },
            "window/showMessageRequest" => {
                if let Ok(ShowMessageParams { typ, message }) = serde_json::from_value(params) {
                    self.output.push(LogSource::Message(typ), &message);
                    self.emit(ServerEvent::Message {
                        kind: typ,
                        text: message,
                    });
                }
                // No action chosen.
                Ok(Value::Null)
            }
            "window/showDocument" => Ok(json!({ "success": false })),
            // The pulled problems are stale: the window pulls them again.
            "workspace/diagnostic/refresh" => {
                self.emit(ServerEvent::DiagnosticsRefresh);
                Ok(Value::Null)
            }
            // "Refresh your semantic tokens, inlay hints, …": we have none.
            method if method.starts_with("workspace/") && method.ends_with("/refresh") => {
                Ok(Value::Null)
            }
            method => Err(format!("{method} is not supported")),
        };
        let response = match result {
            Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
            Err(message) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": METHOD_NOT_FOUND, "message": message },
            }),
        };
        self.write(&response);
    }

    /// The connection is over: pending requests fail, and the exit is reported once.
    fn exited(&self) {
        let (pending, failure) = {
            let mut state = self.state();
            state.phase = Phase::Exited;
            state.queued.clear();
            (std::mem::take(&mut state.pending), state.failure.take())
        };
        for callback in pending.into_values() {
            callback(Err(RequestError::Exited));
        }
        let reason = failure.unwrap_or_else(|| self.exit_reason());
        self.output
            .push(LogSource::Flux, &format!("exited: {reason}"));
        self.emit(ServerEvent::Exited { reason });
    }

    /// The exit status and the last thing the server said on stderr.
    fn exit_reason(&self) -> String {
        let deadline = Instant::now() + EXIT_TIMEOUT;
        let status = loop {
            let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
            let Some(process) = child.as_mut() else {
                break None;
            };
            match process.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if Instant::now() < deadline => {}
                // Closed stdout but still running: of no use any more.
                _ => {
                    let _ = flux_platform::process::kill_tree(process);
                    break process.wait().ok();
                }
            }
            drop(child);
            thread::sleep(Duration::from_millis(10));
        };
        // The last lines may still be on their way.
        let deadline = Instant::now() + Duration::from_millis(300);
        while !self.stderr.closed.load(Ordering::Acquire) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let last_line = self
            .stderr
            .lines
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .back()
            .cloned();
        match (status, last_line) {
            (None, _) => "stopped".to_string(),
            (Some(status), None) => status.to_string(),
            (Some(status), Some(line)) => format!("{status}: {}", truncate(&line, 200)),
        }
    }

    /// The `shutdown` request, `exit`, and a kill if the process lingers.
    pub(in crate::services::client) fn shutdown(&self) {
        let was = {
            let mut state = self.state();
            let was = state.phase;
            if was < Phase::Stopping {
                state.phase = Phase::Stopping;
            }
            was
        };
        if was >= Phase::Stopping {
            return;
        }
        if was == Phase::Ready {
            let (answered, answer) = std_mpsc::channel();
            let callback: Callback = Box::new(move |result| {
                let _ = answered.send(result);
            });
            if self
                .send_request("shutdown", Value::Null, callback, Phase::Stopping)
                .is_some()
            {
                let _ = answer.recv_timeout(SHUTDOWN_TIMEOUT);
            }
        }
        self.write(&notification("exit", Value::Null));
        let deadline = Instant::now() + EXIT_TIMEOUT;
        loop {
            let mut child = self.child.lock().unwrap_or_else(|e| e.into_inner());
            let Some(process) = child.as_mut() else {
                return;
            };
            match process.try_wait() {
                Ok(None) if Instant::now() < deadline => {}
                Ok(Some(_)) => return,
                _ => {
                    let _ = flux_platform::process::kill_tree(process);
                    let _ = process.wait();
                    return;
                }
            }
            drop(child);
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// Kills the process (if it's still ours) and reaps it in the background.
    pub(in crate::services::client) fn kill(&self) {
        {
            let mut state = self.state();
            if state.phase < Phase::Stopping {
                state.phase = Phase::Stopping;
            }
        }
        let child = self.child.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut child) = child {
            let _ = flux_platform::process::kill_tree(&mut child);
            let _ = thread::Builder::new()
                .name(format!("lsp-{}-reaper", self.name))
                .spawn(move || {
                    let _ = child.wait();
                });
        }
    }
}

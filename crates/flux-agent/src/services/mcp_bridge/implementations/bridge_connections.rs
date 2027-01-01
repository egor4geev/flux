//! Flux's side of the bridge: the listeners (Unix socket or FIFO pair, TCP on Windows),
//! one bridge connection's JSON-RPC frames, request keys and tokens.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use futures::channel::mpsc;
use serde_json::Value;

use crate::mcp::{McpReply, McpServer};
use crate::services::mcp_bridge::PendingCall;
#[cfg(unix)]
use crate::services::mcp_bridge::UnixCleanup;
use crate::{AgentError, AgentEvent};

pub(in crate::services::mcp_bridge) fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

static NEXT_BRIDGE_ID: AtomicU64 = AtomicU64::new(1);

#[cfg(unix)]
pub(in crate::services::mcp_bridge) fn start_unix(
    token: String,
    stopped: Arc<AtomicBool>,
    pending: Arc<Mutex<HashMap<String, PendingCall>>>,
    server: Arc<McpServer>,
    events: mpsc::UnboundedSender<AgentEvent>,
) -> Result<(String, UnixCleanup), AgentError> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    let seq = NEXT_BRIDGE_ID.fetch_add(1, Ordering::Relaxed);
    let sock_path =
        std::env::temp_dir().join(format!("flux-mcp-{}-{}.sock", std::process::id(), seq));
    let _ = std::fs::remove_file(&sock_path);

    if let Ok(listener) = UnixListener::bind(&sock_path) {
        let _ = std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o600));
        // Probe whether `AF_UNIX` connect is permitted (macOS seatbelt sandboxes may block it).
        match UnixStream::connect(&sock_path) {
            Ok(probe) => {
                drop(probe);
                let _ = listener.accept();
                let endpoint = sock_path.to_string_lossy().into_owned();
                thread::Builder::new()
                    .name("flux-mcp-bridge".into())
                    .spawn(move || {
                        for stream in listener.incoming() {
                            if stopped.load(Ordering::Relaxed) {
                                break;
                            }
                            let Ok(stream) = stream else {
                                if stopped.load(Ordering::Relaxed) {
                                    break;
                                }
                                continue;
                            };
                            let Ok(write_stream) = stream.try_clone() else {
                                continue;
                            };
                            let server = server.clone();
                            let pending = pending.clone();
                            let events = events.clone();
                            let token = token.clone();
                            let _ = thread::Builder::new().name("flux-mcp-conn".into()).spawn(
                                move || {
                                    handle_connection(
                                        BufReader::new(stream),
                                        Box::new(write_stream),
                                        &token,
                                        &server,
                                        &pending,
                                        &events,
                                    );
                                },
                            );
                        }
                    })
                    .map_err(AgentError::Io)?;
                return Ok((endpoint, UnixCleanup::Socket(sock_path)));
            }
            Err(_) => {
                drop(listener);
                let _ = std::fs::remove_file(&sock_path);
            }
        }
    }

    // Fallback: private `0700` directory with two `0600` FIFOs (works inside strict sandboxes).
    let dir = std::env::temp_dir().join(format!("flux-mcp-{}-{}-fifo", std::process::id(), seq));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(AgentError::Io)?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let req = dir.join("req.fifo");
    let res = dir.join("res.fifo");
    make_fifo(&req).map_err(AgentError::Io)?;
    make_fifo(&res).map_err(AgentError::Io)?;

    let req_bg = req.clone();
    let res_bg = res.clone();
    thread::Builder::new()
        .name("flux-mcp-fifo".into())
        .spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                let Ok(reader_file) = std::fs::File::open(&req_bg) else {
                    break;
                };
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(writer_file) = std::fs::OpenOptions::new().write(true).open(&res_bg) else {
                    break;
                };
                handle_connection(
                    BufReader::new(reader_file),
                    Box::new(writer_file),
                    &token,
                    &server,
                    &pending,
                    &events,
                );
            }
        })
        .map_err(AgentError::Io)?;

    let endpoint = format!("fifo://{}", dir.to_string_lossy());
    Ok((endpoint, UnixCleanup::FifoDir { dir, req, res }))
}

#[cfg(unix)]
fn make_fifo(path: &std::path::Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;

    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "NUL in FIFO path"))?;
    unsafe extern "C" {
        fn mkfifo(path: *const std::ffi::c_char, mode: u16) -> std::ffi::c_int;
    }
    // SAFETY: `c_path` is a valid NUL-terminated path and mode 0o600 is owner read/write only.
    let rc = unsafe { mkfifo(c_path.as_ptr(), 0o600) };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(unix))]
pub(in crate::services::mcp_bridge) fn start_tcp(
    token: String,
    stopped: Arc<AtomicBool>,
    pending: Arc<Mutex<HashMap<String, PendingCall>>>,
    server: Arc<McpServer>,
    events: mpsc::UnboundedSender<AgentEvent>,
) -> Result<String, AgentError> {
    use std::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").map_err(AgentError::Io)?;
    let addr = listener.local_addr().map_err(AgentError::Io)?;
    let endpoint = format!("tcp://{addr}");

    thread::Builder::new()
        .name("flux-mcp-bridge".into())
        .spawn(move || {
            for stream in listener.incoming() {
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(stream) = stream else {
                    if stopped.load(Ordering::Relaxed) {
                        break;
                    }
                    continue;
                };
                let _ = stream.set_nodelay(true);
                let Ok(write_stream) = stream.try_clone() else {
                    continue;
                };
                let server = server.clone();
                let pending = pending.clone();
                let events = events.clone();
                let token = token.clone();
                let _ = thread::Builder::new()
                    .name("flux-mcp-conn".into())
                    .spawn(move || {
                        handle_connection(
                            BufReader::new(stream),
                            Box::new(write_stream),
                            &token,
                            &server,
                            &pending,
                            &events,
                        );
                    });
            }
        })
        .map_err(AgentError::Io)?;
    Ok(endpoint)
}

fn handle_connection<R: BufRead>(
    mut reader: R,
    writer: Box<dyn Write + Send>,
    expected_token: &str,
    server: &McpServer,
    pending: &Arc<Mutex<HashMap<String, PendingCall>>>,
    events: &mpsc::UnboundedSender<AgentEvent>,
) {
    // First line must be the auth handshake `AUTH <token>`.
    let mut auth_line = String::new();
    if reader.read_line(&mut auth_line).unwrap_or(0) == 0 {
        return;
    }
    let Some(given) = auth_line.trim().strip_prefix("AUTH ") else {
        return;
    };
    if given != expected_token {
        return;
    }

    let connection = NEXT_BRIDGE_ID.fetch_add(1, Ordering::Relaxed);
    let writer = Arc::new(Mutex::new(writer));
    let mut active_ids: Vec<String> = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };

        // Handle MCP `notifications/cancelled` so in-flight plugin confirmation cards close.
        if message["method"].as_str() == Some("notifications/cancelled") {
            if let Some(cancelled_id) = message["params"].get("requestId") {
                let cancelled_key = mcp_request_key(connection, cancelled_id);
                if lock(pending).remove(&cancelled_key).is_some() {
                    let _ = events.unbounded_send(AgentEvent::McpCallCancelled {
                        request_id: cancelled_key,
                    });
                }
            }
            continue;
        }

        match server.handle(&message) {
            McpReply::Notification => {}
            McpReply::Respond(response) => {
                if write_json_line(&writer, &response).is_err() {
                    break;
                }
            }
            McpReply::Call {
                id,
                name,
                arguments,
                tool_use_id,
            } => {
                let request_id = mcp_request_key(connection, &id);
                active_ids.push(request_id.clone());
                lock(pending).insert(
                    request_id.clone(),
                    PendingCall {
                        rpc_id: id,
                        writer: writer.clone(),
                    },
                );
                let _ = events.unbounded_send(AgentEvent::McpToolCall {
                    request_id,
                    tool: name,
                    arguments,
                    tool_use_id,
                });
            }
        }
    }

    // Cancel any calls still waiting on this disconnected bridge client.
    let mut guard = lock(pending);
    for id in active_ids {
        if guard.remove(&id).is_some() {
            let _ = events.unbounded_send(AgentEvent::McpCallCancelled { request_id: id });
        }
    }
}

/// A call's name for Flux. An agent has a connection for itself and one for each of its own agents,
/// and every one of them counts its calls from the beginning.
fn mcp_request_key(connection: u64, id: &Value) -> String {
    match id {
        Value::String(s) => format!("mcp-{connection}-s{s}"),
        id => format!("mcp-{connection}-{id}"),
    }
}

pub(in crate::services::mcp_bridge) fn write_json_line(
    writer: &Arc<Mutex<Box<dyn Write + Send>>>,
    value: &Value,
) -> io::Result<()> {
    let mut line = serde_json::to_string(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    line.push('\n');
    let mut guard = lock(writer);
    guard.write_all(line.as_bytes())?;
    guard.flush()
}

pub(in crate::services::mcp_bridge) fn generate_token() -> String {
    let seq = NEXT_BRIDGE_ID.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("{pid:x}-{seq:x}-{nanos:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ToolSpec;
    use serde_json::json;

    /// Two agents of one session call a tool, each as its call number 1.
    #[test]
    fn the_same_number_in_two_connections_is_two_calls() {
        let server = Arc::new(McpServer::new(vec![ToolSpec {
            name: "run_execute".into(),
            title: String::new(),
            description: String::new(),
            input_schema: json!({ "type": "object" }),
            read_only: false,
            self_confirm: true,
        }]));
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let (sender, mut events) = mpsc::unbounded();
        let connect = || {
            let (reader, mut writer) = io::pipe().unwrap();
            let call = json!({
                "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "run_execute" }
            });
            writeln!(writer, "AUTH secret\n{call}").unwrap();
            let (server, pending, events) = (server.clone(), pending.clone(), sender.clone());
            let connection = thread::spawn(move || {
                let reader = BufReader::new(reader);
                let answers = Box::new(io::sink());
                handle_connection(reader, answers, "secret", &server, &pending, &events);
            });
            (writer, connection)
        };
        let (first, first_connection) = connect();
        let (second, second_connection) = connect();
        let mut called = |count: usize| -> Vec<String> {
            let mut calls = Vec::new();
            while calls.len() < count {
                match futures::executor::block_on(futures::StreamExt::next(&mut events)).unwrap() {
                    AgentEvent::McpToolCall { request_id, .. } => calls.push(request_id),
                    AgentEvent::McpCallCancelled { request_id } => calls.push(request_id),
                    event => panic!("{event:?}"),
                }
            }
            calls
        };
        let calls = called(2);
        assert_ne!(calls[0], calls[1]);
        assert_eq!(lock(&pending).len(), 2);
        // One of the agents has gone: only its own call is taken back.
        drop(second);
        second_connection.join().unwrap();
        let gone = called(1);
        assert!(calls.contains(&gone[0]));
        assert_eq!(lock(&pending).len(), 1);
        assert!(!lock(&pending).contains_key(&gone[0]));
        drop(first);
        first_connection.join().unwrap();
        assert!(lock(&pending).is_empty());
    }
}

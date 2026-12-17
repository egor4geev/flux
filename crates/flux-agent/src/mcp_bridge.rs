//! Stdio-to-local-IPC MCP bridge for coding agents.
//!
//! ACP servers such as `agy acp` spawn MCP servers configured in `session/new.mcpServers` as stdio
//! subprocesses. Flux registers itself (`flux --mcp-bridge <endpoint>`) as the `"flux"` stdio MCP
//! server; the bridge process connects back to [`McpBridgeServer`] inside the live Flux session
//! and relays newline-delimited JSON-RPC frames bidirectionally.
//!
//! - On Unix (macOS / Linux): binds a private `0600` Unix domain socket in `temp_dir` (no firewall
//!   prompt, no TCP port). If the environment's sandbox blocks `AF_UNIX` connections, falls back
//!   automatically to a private `0600` named-pipe (FIFO) pair (`fifo://<dir>`) so subprocess IPC
//!   still works end-to-end.
//! - On Windows: binds a `127.0.0.1:0` TCP loopback listener authenticated with a random
//!   per-session hex token passed in `FLUX_MCP_TOKEN`.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::mcp::{McpReply, McpServer, ToolOutput, ToolSpec};
use crate::{AgentError, AgentEvent};
use futures::channel::mpsc;
use serde_json::{Value, json};

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

/// Launch configuration shared by agents that support stdio MCP servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerEntry {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl McpServerEntry {
    /// ACP representation for session/new, session/load and session/resume.
    pub fn to_json(&self) -> Value {
        let env: Vec<Value> = self
            .env
            .iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect();
        json!({
            "name": self.name,
            "command": self.command,
            "args": self.args,
            "env": env,
        })
    }
}

/// Environment variable carrying the per-session authentication token to the bridge subprocess.
pub const MCP_BRIDGE_TOKEN_ENV: &str = "FLUX_MCP_TOKEN";

/// CLI flag recognized by `flux` (and test helpers) to run in stdio MCP bridge mode.
pub const MCP_BRIDGE_FLAG: &str = "--mcp-bridge";

static NEXT_BRIDGE_ID: AtomicU64 = AtomicU64::new(1);

struct PendingCall {
    rpc_id: Value,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
}

#[cfg(unix)]
enum UnixCleanup {
    Socket(std::path::PathBuf),
    FifoDir {
        dir: std::path::PathBuf,
        req: std::path::PathBuf,
        res: std::path::PathBuf,
    },
}

/// Host-side MCP bridge listener owned by one live agent session.
pub struct McpBridgeServer {
    endpoint: String,
    token: String,
    stopped: Arc<AtomicBool>,
    pending: Arc<Mutex<HashMap<String, PendingCall>>>,
    #[cfg(unix)]
    cleanup: UnixCleanup,
}

impl McpBridgeServer {
    /// Starts a new local IPC listener serving `tools` and emitting tool invocations on `events`.
    pub fn start(
        tools: Vec<ToolSpec>,
        events: mpsc::UnboundedSender<AgentEvent>,
    ) -> Result<Self, AgentError> {
        let token = generate_token();
        let stopped = Arc::new(AtomicBool::new(false));
        let pending: Arc<Mutex<HashMap<String, PendingCall>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let server = Arc::new(McpServer::new(tools));

        #[cfg(unix)]
        let (endpoint, cleanup) = start_unix(
            token.clone(),
            stopped.clone(),
            pending.clone(),
            server,
            events,
        )?;

        #[cfg(not(unix))]
        let endpoint = start_tcp(
            token.clone(),
            stopped.clone(),
            pending.clone(),
            server,
            events,
        )?;

        Ok(Self {
            endpoint,
            token,
            stopped,
            pending,
            #[cfg(unix)]
            cleanup,
        })
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Builds the stdio server entry that launches `bridge_program` in `--mcp-bridge` mode.
    pub fn server_entry(&self, bridge_program: &str, prefix_args: &[String]) -> McpServerEntry {
        let mut args = prefix_args.to_vec();
        args.push(MCP_BRIDGE_FLAG.to_string());
        args.push(self.endpoint.clone());
        McpServerEntry {
            name: crate::mcp::SERVER.to_string(),
            command: bridge_program.to_string(),
            args,
            env: vec![(MCP_BRIDGE_TOKEN_ENV.to_string(), self.token.clone())],
        }
    }

    /// Completes a previously emitted [`AgentEvent::McpToolCall`].
    pub fn answer_tool(&self, request_id: &str, output: ToolOutput) -> Result<(), AgentError> {
        let Some(call) = lock(&self.pending).remove(request_id) else {
            return Ok(());
        };
        let response = McpServer::result(&call.rpc_id, &output);
        write_json_line(&call.writer, &response).map_err(AgentError::Io)
    }

    /// Stops accepting new bridge connections and cleans up local IPC files.
    pub fn stop(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        lock(&self.pending).clear();
        #[cfg(unix)]
        match &self.cleanup {
            UnixCleanup::Socket(path) => {
                let _ = std::os::unix::net::UnixStream::connect(path);
                let _ = std::fs::remove_file(path);
            }
            UnixCleanup::FifoDir { dir, req, res } => {
                // O_RDWR on a FIFO never blocks and immediately wakes a blocked O_RDONLY opener.
                let _ = std::fs::OpenOptions::new().read(true).write(true).open(req);
                let _ = std::fs::remove_file(req);
                let _ = std::fs::remove_file(res);
                let _ = std::fs::remove_dir(dir);
            }
        }
        #[cfg(not(unix))]
        {
            if let Some(addr) = self.endpoint.strip_prefix("tcp://") {
                let _ = std::net::TcpStream::connect(addr);
            }
        }
    }
}

impl Drop for McpBridgeServer {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(unix)]
fn start_unix(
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
fn start_tcp(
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
                let cancelled_key = mcp_request_key(cancelled_id);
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
                let request_id = mcp_request_key(&id);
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

fn mcp_request_key(id: &Value) -> String {
    let seq = NEXT_BRIDGE_ID.fetch_add(1, Ordering::Relaxed);
    match id {
        Value::String(s) => format!("mcp-{s}"),
        Value::Number(n) => format!("mcp-{n}"),
        _ => format!("mcp-{seq}"),
    }
}

fn write_json_line(writer: &Arc<Mutex<Box<dyn Write + Send>>>, value: &Value) -> io::Result<()> {
    let mut line = serde_json::to_string(value)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    line.push('\n');
    let mut guard = lock(writer);
    guard.write_all(line.as_bytes())?;
    guard.flush()
}

fn generate_token() -> String {
    let seq = NEXT_BRIDGE_ID.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    format!("{pid:x}-{seq:x}-{nanos:x}")
}

/// Entrypoint invoked by `flux --mcp-bridge <endpoint>` (before starting gpui).
///
/// Connects to the host Flux window's [`McpBridgeServer`], sends `AUTH <token>`, and forwards
/// newline-delimited JSON-RPC traffic between stdin/stdout and the local IPC channel until EOF.
pub fn run_stdio_bridge(endpoint: &str, token: Option<&str>) -> io::Result<()> {
    let token = token
        .map(str::to_string)
        .or_else(|| std::env::var(MCP_BRIDGE_TOKEN_ENV).ok())
        .unwrap_or_default();

    if let Some(dir) = endpoint.strip_prefix("fifo://") {
        let dir = std::path::Path::new(dir);
        let req = std::fs::OpenOptions::new()
            .write(true)
            .open(dir.join("req.fifo"))?;
        let res = std::fs::File::open(dir.join("res.fifo"))?;
        return relay_stdio(res, req, &token);
    }

    if let Some(addr) = endpoint.strip_prefix("tcp://") {
        let stream = std::net::TcpStream::connect(addr)?;
        let _ = stream.set_nodelay(true);
        let reader = stream.try_clone()?;
        return relay_stdio(reader, stream, &token);
    }

    #[cfg(unix)]
    {
        let stream = std::os::unix::net::UnixStream::connect(endpoint)?;
        let reader = stream.try_clone()?;
        relay_stdio(reader, stream, &token)
    }

    #[cfg(not(unix))]
    {
        let stream = std::net::TcpStream::connect(endpoint)?;
        let _ = stream.set_nodelay(true);
        let reader = stream.try_clone()?;
        relay_stdio(reader, stream, &token)
    }
}

fn relay_stdio<R, W>(socket_read: R, socket_write: W, token: &str) -> io::Result<()>
where
    R: io::Read + Send + 'static,
    W: Write + Send + 'static,
{
    relay(
        socket_read,
        socket_write,
        io::stdin().lock(),
        || io::stdout().lock(),
        token,
    )
}

/// Relays lines between the agent (`input` → socket, socket → `output`) until the agent closes
/// `input`. Then it returns at once, without waiting for Flux to close the socket: the agent has
/// gone or is done with the tools, and a bridge left behind would run until Flux quits — a stray
/// process of Flux's, which macOS shows as Flux still open and ⌘Q asks about.
fn relay<R, W, I, O>(
    socket_read: R,
    mut socket_write: W,
    input: I,
    output: impl FnOnce() -> O + Send + 'static,
    token: &str,
) -> io::Result<()>
where
    R: io::Read + Send + 'static,
    W: Write + Send + 'static,
    I: io::Read,
    O: Write,
{
    writeln!(socket_write, "AUTH {token}")?;
    socket_write.flush()?;

    // Socket -> agent; detached: it ends with the process once the agent has gone.
    thread::Builder::new()
        .name("mcp-bridge-out".into())
        .spawn(move || {
            let mut reader = BufReader::new(socket_read);
            let mut out = output();
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if out.write_all(line.as_bytes()).is_err() || out.flush().is_err() {
                            break;
                        }
                    }
                }
            }
        })?;

    // Agent -> socket on the calling thread.
    let mut input = BufReader::new(input);
    let mut line = String::new();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if socket_write.write_all(line.as_bytes()).is_err() || socket_write.flush().is_err()
                {
                    break;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;
    use futures::executor::block_on;

    #[cfg(unix)]
    #[test]
    fn the_bridge_ends_when_its_agent_closes_stdin_even_if_flux_keeps_the_socket() {
        use std::os::unix::net::UnixStream;
        use std::sync::mpsc as std_mpsc;
        use std::time::Duration;

        // Flux's side stays open the whole test, as a live MCP server does.
        let (bridge_side, flux_side) = UnixStream::pair().unwrap();
        let reader = bridge_side.try_clone().unwrap();
        let (done_tx, done_rx) = std_mpsc::channel();
        thread::spawn(move || {
            // The agent sent one line and closed its end of the pipe.
            let input = io::Cursor::new(b"{\"jsonrpc\":\"2.0\",\"method\":\"ping\"}\n".to_vec());
            let result = relay(reader, bridge_side, input, io::sink, "secret");
            let _ = done_tx.send(result.is_ok());
        });
        assert_eq!(
            done_rx.recv_timeout(Duration::from_secs(5)),
            Ok(true),
            "the bridge waited for Flux to close the socket"
        );
        let mut got = String::new();
        let mut flux_reader = BufReader::new(&flux_side);
        flux_reader.read_line(&mut got).unwrap();
        assert_eq!(got, "AUTH secret\n");
        got.clear();
        flux_reader.read_line(&mut got).unwrap();
        assert!(got.contains("\"ping\""));
        drop(flux_side);
    }

    #[test]
    fn bridge_handles_discover_initialize_list_and_tool_call() {
        let (tx, mut rx) = mpsc::unbounded();
        let bridge = McpBridgeServer::start(
            vec![ToolSpec {
                name: "get_diagnostics".into(),
                title: "Get Diagnostics".into(),
                description: "Reads LSP diagnostics.".into(),
                input_schema: json!({"type": "object", "properties": {}}),
                read_only: true,
                self_confirm: false,
            }],
            tx,
        )
        .expect("start bridge");

        let endpoint = bridge.endpoint().to_string();
        let token = bridge.token().to_string();

        let client = thread::spawn(move || {
            let (mut reader, mut writer): (Box<dyn BufRead>, Box<dyn Write>) =
                if let Some(dir) = endpoint.strip_prefix("fifo://") {
                    let dir = std::path::Path::new(dir);
                    let w = std::fs::OpenOptions::new()
                        .write(true)
                        .open(dir.join("req.fifo"))
                        .unwrap();
                    let r = std::fs::File::open(dir.join("res.fifo")).unwrap();
                    (Box::new(BufReader::new(r)), Box::new(w))
                } else if let Some(addr) = endpoint.strip_prefix("tcp://") {
                    let s = std::net::TcpStream::connect(addr).unwrap();
                    let r = s.try_clone().unwrap();
                    (Box::new(BufReader::new(r)), Box::new(s))
                } else {
                    #[cfg(unix)]
                    {
                        let s = std::os::unix::net::UnixStream::connect(&endpoint).unwrap();
                        let r = s.try_clone().unwrap();
                        (Box::new(BufReader::new(r)), Box::new(s))
                    }
                    #[cfg(not(unix))]
                    {
                        let s = std::net::TcpStream::connect(&endpoint).unwrap();
                        let r = s.try_clone().unwrap();
                        (Box::new(BufReader::new(r)), Box::new(s))
                    }
                };

            writeln!(writer, "AUTH {token}").unwrap();
            writer.flush().unwrap();

            fn send_recv(writer: &mut dyn Write, reader: &mut dyn BufRead, msg: Value) -> Value {
                writeln!(writer, "{msg}").unwrap();
                writer.flush().unwrap();
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                serde_json::from_str(&line).unwrap()
            }

            let disc = send_recv(
                &mut *writer,
                &mut *reader,
                json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover"}),
            );
            assert_eq!(disc["error"]["code"], -32601);

            let init = send_recv(
                &mut *writer,
                &mut *reader,
                json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {"protocolVersion": "2025-11-25"}}),
            );
            assert_eq!(init["result"]["serverInfo"]["name"], "flux");

            let list = send_recv(
                &mut *writer,
                &mut *reader,
                json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}),
            );
            assert_eq!(list["result"]["tools"][0]["name"], "get_diagnostics");

            let call = send_recv(
                &mut *writer,
                &mut *reader,
                json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "get_diagnostics", "arguments": {"path": "main.rs"}}}),
            );
            assert_eq!(call["result"]["content"][0]["text"], "0 errors");
            assert_eq!(call["result"]["isError"], false);
        });

        let event = block_on(rx.next()).expect("mcp event");
        let AgentEvent::McpToolCall {
            request_id,
            tool,
            arguments,
            ..
        } = event
        else {
            panic!("expected McpToolCall, got {event:?}");
        };
        assert_eq!(tool, "get_diagnostics");
        assert_eq!(arguments["path"], "main.rs");
        bridge
            .answer_tool(&request_id, ToolOutput::text("0 errors"))
            .expect("answer tool");

        client.join().expect("client finished cleanly");
        bridge.stop();
    }
}

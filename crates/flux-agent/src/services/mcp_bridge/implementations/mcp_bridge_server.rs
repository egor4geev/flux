use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use futures::channel::mpsc;

use crate::mcp::{McpServer, ToolOutput, ToolSpec};
#[cfg(not(unix))]
use crate::services::mcp_bridge::start_tcp;
use crate::services::mcp_bridge::{
    McpBridgeServer, McpServerEntry, PendingCall, generate_token, lock, write_json_line,
};
#[cfg(unix)]
use crate::services::mcp_bridge::{UnixCleanup, start_unix};
use crate::{AgentError, AgentEvent};

/// Environment variable carrying the per-session authentication token to the bridge subprocess.
pub const MCP_BRIDGE_TOKEN_ENV: &str = "FLUX_MCP_TOKEN";

/// CLI flag recognized by `flux` (and test helpers) to run in stdio MCP bridge mode.
pub const MCP_BRIDGE_FLAG: &str = "--mcp-bridge";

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

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt;
    use futures::executor::block_on;
    use serde_json::{Value, json};
    use std::io::{BufRead, BufReader, Write};
    use std::thread;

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

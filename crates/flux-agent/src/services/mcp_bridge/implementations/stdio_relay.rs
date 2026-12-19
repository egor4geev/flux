//! The bridge process (`flux --mcp-bridge`): relays the agent's stdio to Flux's endpoint.

use std::io::{self, BufRead, BufReader, Write};
use std::thread;

use crate::services::mcp_bridge::MCP_BRIDGE_TOKEN_ENV;

/// Entrypoint invoked by `flux --mcp-bridge <endpoint>` (before starting gpui).
///
/// Connects to the host Flux window's [`McpBridgeServer`](crate::mcp_bridge::McpBridgeServer), sends `AUTH <token>`, and forwards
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

#[cfg(all(test, unix))]
mod tests {
    use super::*;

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
}

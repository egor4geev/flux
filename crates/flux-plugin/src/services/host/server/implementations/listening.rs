//! Accepting connections and serving each on its own thread.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

use crate::log::Level;
use crate::services::host::server::{Connection, Shared};

/// Writing to a client that doesn't read gives up after this long.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

/// How often the threads look around: the accept loop for the stop, a stream for its client, a
/// WebSocket for the plugin's messages.
pub(in crate::services::host::server) const TICK: Duration = Duration::from_millis(25);

pub(in crate::services::host::server) fn not_running() -> String {
    "The plugin's server isn't running".into()
}

/// The accepting thread: a thread per connection, until the server stops.
pub(in crate::services::host::server) fn accept(shared: Arc<Shared>) {
    while !shared.stopped() {
        let accepted = match &*shared.listener.lock().unwrap() {
            Some(listener) => listener.accept(),
            None => return,
        };
        match accepted {
            Ok((stream, _)) => {
                let spawned = std::thread::Builder::new()
                    .name("plugin server connection".into())
                    .spawn({
                        let shared = shared.clone();
                        move || serve(stream, shared)
                    });
                if let Err(err) = spawned {
                    shared.log(
                        Level::Warn,
                        &format!("Server: couldn't start a thread: {err}"),
                    );
                }
            }
            Err(err) if err.kind() == ErrorKind::WouldBlock => std::thread::sleep(TICK),
            Err(err) => {
                shared.log(Level::Warn, &format!("Server: couldn't accept: {err}"));
                std::thread::sleep(TICK);
            }
        }
    }
}

/// A connection's thread.
fn serve(stream: TcpStream, shared: Arc<Shared>) {
    // An accepted socket keeps the listener's non-blocking mode on macOS.
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(WRITE_TIMEOUT));
    let id = shared.next_id();
    if let Ok(clone) = stream.try_clone() {
        shared.connections.lock().unwrap().insert(id, clone);
    }
    // Stopped while the connection was being accepted: the stop didn't see it.
    if !shared.stopped() {
        Connection {
            stream,
            buffer: Vec::new(),
            shared: shared.clone(),
        }
        .serve();
    }
    shared.connections.lock().unwrap().remove(&id);
}

/// The path of a request target without its query (they carry codes and tokens), for the log.
pub(in crate::services::host::server) fn path_of(target: &str) -> &str {
    target.split(['?', '#']).next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_in_the_log_have_no_query() {
        assert_eq!(path_of("/callback?code=secret"), "/callback");
        assert_eq!(path_of("/"), "/");
    }
}

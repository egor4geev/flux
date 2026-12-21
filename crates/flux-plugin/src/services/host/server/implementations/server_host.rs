//! The `server` interface: the plugin's local HTTP server.

use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::api::bindings::flux::plugin::server;
use crate::log::Level;
use crate::runtime::State;
use crate::services::host::server::{Answer, Outgoing, Part, Shared, accept, not_running};
use crate::services::host::window::missing;

/// A request the plugin doesn't answer in this time gets 504.
pub(in crate::services::host::server) const ANSWER_TIMEOUT: Duration = if cfg!(test) {
    Duration::from_secs(2)
} else {
    Duration::from_secs(60)
};

impl server::Host for State {
    fn listen(&mut self, port: Option<u16>) -> Result<u16, String> {
        let host = &mut self.host;
        if !host.entry.manifest.permissions.server {
            return Err(missing("run a server", "server = true"));
        }
        host.server.stop();
        let wanted = port.unwrap_or(0);
        let listener = TcpListener::bind(("127.0.0.1", wanted))
            .map_err(|err| format!("Couldn't listen on 127.0.0.1:{wanted}: {err}"))?;
        let port = listener
            .local_addr()
            .map_err(|err| format!("Couldn't listen on 127.0.0.1:{wanted}: {err}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|err| format!("Couldn't listen on 127.0.0.1:{port}: {err}"))?;
        let shared = Arc::new(Shared {
            port,
            listener: Mutex::new(Some(listener)),
            stop: AtomicBool::new(false),
            next_id: AtomicU64::new(1),
            events: host.events.clone(),
            log: host.log.clone(),
            signal: host.signal.clone(),
            pending: Mutex::default(),
            streams: Mutex::default(),
            sockets: Mutex::default(),
            connections: Mutex::default(),
        });
        std::thread::Builder::new()
            .name(format!("plugin {} server", host.id))
            .spawn({
                let shared = shared.clone();
                move || accept(shared)
            })
            .map_err(|err| format!("Couldn't start the server's thread: {err}"))?;
        shared.log(Level::Info, &format!("Server listens on 127.0.0.1:{port}"));
        host.server.running = Some(shared);
        Ok(port)
    }

    fn stop(&mut self) {
        self.host.server.stop();
    }

    fn respond(&mut self, request: u64, response: server::ServerResponse) {
        if let Some(answer) = self.pending(request, "server.respond") {
            let _ = answer.send(Answer::Whole(response));
        }
    }

    fn respond_stream(&mut self, request: u64, status: u16, headers: Vec<(String, String)>) {
        let Some(answer) = self.pending(request, "server.respond-stream") else {
            return;
        };
        let Some(shared) = &self.host.server.running else {
            return;
        };
        // The stream is known before the connection's thread hears of it: `send-chunk` right after
        // this call finds it.
        let (parts, receiver) = mpsc::channel();
        shared.streams.lock().unwrap().insert(request, parts);
        let _ = answer.send(Answer::Stream {
            status,
            headers,
            parts: receiver,
        });
    }

    fn send_chunk(&mut self, request: u64, chunk: Vec<u8>) -> Result<(), String> {
        let closed = || format!("The stream of the request {request} is closed");
        let shared = self.host.server.running.as_ref().ok_or_else(not_running)?;
        let streams = shared.streams.lock().unwrap();
        let parts = streams.get(&request).ok_or_else(closed)?;
        parts.send(Part::Chunk(chunk)).map_err(|_| closed())
    }

    fn end_stream(&mut self, request: u64) {
        let Some(shared) = &self.host.server.running else {
            return;
        };
        if let Some(parts) = shared.streams.lock().unwrap().remove(&request) {
            let _ = parts.send(Part::End);
        }
    }

    fn ws_send(&mut self, connection: u64, message: server::WsMessage) -> Result<(), String> {
        let closed = || format!("The WebSocket connection {connection} is closed");
        let shared = self.host.server.running.as_ref().ok_or_else(not_running)?;
        let sockets = shared.sockets.lock().unwrap();
        let socket = sockets.get(&connection).ok_or_else(closed)?;
        socket
            .send(Outgoing::Message(message))
            .map_err(|_| closed())
    }

    fn ws_close(&mut self, connection: u64) {
        let Some(shared) = &self.host.server.running else {
            return;
        };
        if let Some(socket) = shared.sockets.lock().unwrap().get(&connection) {
            let _ = socket.send(Outgoing::Close);
        }
    }
}

impl State {
    /// The request waiting for the plugin's answer; a warning in the log when there is none (the
    /// author looks there).
    fn pending(&mut self, request: u64, what: &str) -> Option<Sender<Answer>> {
        let answer = self
            .host
            .server
            .running
            .as_ref()
            .and_then(|shared| shared.pending.lock().unwrap().remove(&request));
        if answer.is_none() {
            self.host.warn(&format!(
                "{what}: no request {request} waits for an answer (answered already, waited \
                 longer than {} s, or the server isn't running)",
                ANSWER_TIMEOUT.as_secs()
            ));
        }
        answer
    }
}

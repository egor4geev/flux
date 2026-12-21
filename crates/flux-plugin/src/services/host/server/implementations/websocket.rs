//! A connection upgraded to a WebSocket.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use tungstenite::protocol::WebSocket;
use tungstenite::{Bytes, Message};

use crate::api::bindings::flux::plugin::server;
use crate::api::events::Event;
use crate::services::host::server::{Outgoing, Shared};

/// How long a WebSocket closed by the plugin waits for the client's close.
const CLOSE_WAIT: Duration = Duration::from_secs(2);

/// Reads the client's frames in slices of [`TICK`], and between them writes the plugin's
/// messages; returns when the connection is over.
pub(in crate::services::host::server) fn serve_websocket(
    socket: &mut WebSocket<TcpStream>,
    connection: u64,
    messages: &Receiver<Outgoing>,
    shared: &Shared,
) {
    let mut closing: Option<Instant> = None;
    loop {
        loop {
            match messages.try_recv() {
                Ok(Outgoing::Message(message)) => {
                    let message = match message {
                        server::WsMessage::Text(text) => Message::text(text),
                        server::WsMessage::Binary(bytes) => Message::Binary(Bytes::from(bytes)),
                    };
                    if socket.send(message).is_err() {
                        return;
                    }
                }
                Ok(Outgoing::Close) if closing.is_none() => {
                    closing = Some(Instant::now());
                    let _ = socket.close(None);
                    let _ = socket.flush();
                }
                Ok(Outgoing::Close) => {}
                Err(TryRecvError::Empty) => break,
                // The server stopped.
                Err(TryRecvError::Disconnected) => return,
            }
        }
        if shared.stopped() || closing.is_some_and(|since| since.elapsed() > CLOSE_WAIT) {
            return;
        }
        match socket.read() {
            Ok(Message::Text(text)) => {
                let text = text.as_str().to_string();
                shared.events.send(Event::WsMessage((
                    connection,
                    server::WsMessage::Text(text),
                )));
            }
            Ok(Message::Binary(bytes)) => {
                shared.events.send(Event::WsMessage((
                    connection,
                    server::WsMessage::Binary(bytes.to_vec()),
                )));
            }
            // Pings are answered by tungstenite itself; a close is answered on the next write.
            Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_)) => {}
            Ok(Message::Close(_)) => {
                let _ = socket.flush();
            }
            Err(tungstenite::Error::Io(err))
                if matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
    }
}

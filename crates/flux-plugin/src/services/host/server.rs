//! `server`: the plugin's server on 127.0.0.1, as the manifest's `server` permission allows —
//! HTTP (whole answers and streams) and WebSocket. Its threads post `server-request`,
//! `stream-closed`, `ws-opened`, `ws-message` and `ws-closed` events into the plugin's queue; a
//! request whose `Host` isn't the server's own gets 403 without the plugin, one without an answer
//! for [`ANSWER_TIMEOUT`] gets 504. The server stops when the plugin does ([`Server`]).
//!
//! A thread accepts connections, and each connection has a thread of its own: it reads a request
//! (keep-alive: then the next one), hands it to the plugin and waits for the answer — whole, or a
//! stream of chunks (server-sent events) the plugin sends while the connection's thread watches
//! the client. A WebSocket upgrade is answered here (101 with the accept key), then the
//! connection's thread reads frames in short slices and writes the plugin's messages between them.

/// The enums, one per file.
mod enums {
    pub(super) mod answer;
    pub(super) mod outgoing;
    pub(super) mod part;
}
/// The structs, one per file.
mod structs {
    pub(super) mod connection;
    pub(super) mod head;
    pub(super) mod plugin_server;
    pub(super) mod refusal;
    pub(super) mod shared;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod connection;
    pub(super) mod head;
    pub(super) mod listening;
    pub(super) mod plugin_server;
    pub(super) mod server_host;
    pub(super) mod shared;
    pub(super) mod websocket;
}

pub(crate) use structs::plugin_server::Server;

use enums::answer::Answer;
use enums::outgoing::Outgoing;
use enums::part::Part;
use implementations::listening::{TICK, accept, not_running, path_of};
use implementations::server_host::ANSWER_TIMEOUT;
use implementations::websocket::serve_websocket;
use structs::connection::Connection;
use structs::head::Head;
use structs::refusal::Refusal;
use structs::shared::Shared;

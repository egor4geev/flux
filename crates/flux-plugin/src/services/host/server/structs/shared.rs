use std::collections::HashMap;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use crate::host::LogSignal;
use crate::log::PluginLog;
use crate::runtime::EventSender;
use crate::services::host::server::{Answer, Outgoing, Part};

/// What the server's threads share with the plugin's calls.
pub(in crate::services::host::server) struct Shared {
    pub(in crate::services::host::server) port: u16,
    /// Taken (closed) when the server stops: a new connection is refused at once.
    pub(in crate::services::host::server) listener: Mutex<Option<TcpListener>>,
    pub(in crate::services::host::server) stop: AtomicBool,
    /// Ids of requests and connections: one sequence, so that they never mix up.
    pub(in crate::services::host::server) next_id: AtomicU64,
    pub(in crate::services::host::server) events: EventSender,
    pub(in crate::services::host::server) log: PluginLog,
    pub(in crate::services::host::server) signal: Arc<LogSignal>,
    /// Requests waiting for the plugin's answer.
    pub(in crate::services::host::server) pending: Mutex<HashMap<u64, Sender<Answer>>>,
    /// Streamed answers in progress.
    pub(in crate::services::host::server) streams: Mutex<HashMap<u64, Sender<Part>>>,
    /// Open WebSocket connections.
    pub(in crate::services::host::server) sockets: Mutex<HashMap<u64, Sender<Outgoing>>>,
    /// Every open connection: shut down when the server stops.
    pub(in crate::services::host::server) connections: Mutex<HashMap<u64, TcpStream>>,
}

use std::sync::mpsc::Receiver;

use crate::api::bindings::flux::plugin::server;
use crate::services::host::server::Part;

/// The plugin's answer to a request.
pub(in crate::services::host::server) enum Answer {
    Whole(server::ServerResponse),
    Stream {
        status: u16,
        headers: Vec<(String, String)>,
        parts: Receiver<Part>,
    },
}

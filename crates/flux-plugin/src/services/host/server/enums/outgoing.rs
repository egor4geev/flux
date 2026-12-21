use crate::api::bindings::flux::plugin::server;

/// What the plugin sends to a WebSocket connection.
pub(in crate::services::host::server) enum Outgoing {
    Message(server::WsMessage),
    Close,
}

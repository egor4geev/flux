use std::net::TcpStream;
use std::sync::Arc;

use crate::services::host::server::Shared;

pub(in crate::services::host::server) struct Connection {
    pub(in crate::services::host::server) stream: TcpStream,
    /// Bytes read and not used yet: the rest of a head, a body, the next request.
    pub(in crate::services::host::server) buffer: Vec<u8>,
    pub(in crate::services::host::server) shared: Arc<Shared>,
}

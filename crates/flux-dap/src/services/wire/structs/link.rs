use std::{net::TcpStream, sync::mpsc::Sender};
pub(crate) struct Link {
    pub(in crate::services::wire) socket: Option<TcpStream>,
    pub(in crate::services::wire) writer: Sender<Vec<u8>>,
    pub(in crate::services::wire) seq: u64,
}

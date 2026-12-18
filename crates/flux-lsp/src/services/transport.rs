//! JSON-RPC over stdio: `Content-Length` framing, reading and writing on background threads.

/// The structs, one per file.
mod structs {
    pub(super) mod stderr;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod messages;
    pub(super) mod stderr_reader;
}

pub(crate) use implementations::messages::frame;
pub(crate) use implementations::messages::read_message;
pub(crate) use implementations::messages::spawn_writer;
pub(crate) use implementations::stderr_reader::spawn_stderr;
pub(crate) use structs::stderr::Stderr;

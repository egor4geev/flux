//! The plugin's stdout and stderr: lines into its log, the window told about new ones.

/// The structs, one per file.
mod structs {
    pub(super) mod log_signal;
    pub(super) mod log_stream;
    pub(super) mod stream_inner;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod log_signal;
    pub(super) mod log_stream;
}

pub(crate) use structs::log_signal::LogSignal;
pub(crate) use structs::log_stream::LogStream;

use structs::stream_inner::StreamInner;

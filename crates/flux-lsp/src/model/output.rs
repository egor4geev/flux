//! What a server said, for "Show Log" (part 10.5): its stderr, its `window/logMessage` and
//! `window/showMessage`, and what Flux noted (started, the server's status, exited) — the last few
//! thousand lines, each with the time since the start. The window keeps it after the server is
//! gone: the log of a server that crashed or couldn't load the project is the one worth reading.

/// The enums, one per file.
mod enums {
    pub(super) mod log_source;
}
/// The structs, one per file.
mod structs {
    pub(super) mod line;
    pub(super) mod server_log;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod error_extraction;
    mod log_source;
    mod server_log;
}

pub use enums::log_source::LogSource;
use implementations::error_extraction::last_error_in;
use structs::line::Line;
pub use structs::server_log::ServerLog;

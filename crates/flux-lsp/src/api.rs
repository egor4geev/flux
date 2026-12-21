//! The server events, installation sources, diagnostic reports and snippets the editor uses.

/// The enums, one per file.
mod enums {
    pub(super) mod health;
    pub(super) mod install;
    pub(super) mod pulled_report;
    pub(super) mod server_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod snippet;
}

pub use enums::health::Health;
pub use enums::install::Install;
pub use enums::pulled_report::PulledReport;
pub use enums::server_event::ServerEvent;
pub use structs::snippet::Snippet;

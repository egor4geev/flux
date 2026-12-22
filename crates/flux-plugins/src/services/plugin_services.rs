//! The plugins' services (API 0.5, FluxGram part 1): a plugin with `service = true` runs one more
//! instance for the whole app next to the one in each window ([`InstanceRole::Service`]). Its
//! messages to the windows' instances and theirs to it go thread to thread
//! (`flux_plugin::plugin_services`); this module owns the service instances and carries out the calls a
//! service makes to the app.
//!
//! - It starts when the first window starts the plugin (`window_started`; a window that starts it
//!   later finds it running) — not at launch: a plugin no window runs (all of them closed before it
//!   was turned on) costs nothing. A window that starts a new version of the plugin (a dev reload,
//!   an update, an install over it) starts the service again with it; a stopped service starts
//!   again when a window (re)starts the plugin — the Restart of its notification.
//! - It stops when the plugin is turned off or removed (`stop`), and when Flux quits (its
//!   `deactivate` gets up to `QUIT_WAIT` to close what it holds). Closing the last window
//!   doesn't stop it.
//! - A service that stops by itself (a panic, a limit) is told like a window's instance: a
//!   notification in the active window with Restart, Disable and Details.
//! - Its notifications go to the window the user works in (and their updates to that window);
//!   the `status` lines of its settings page to every window; `settings-changed` reaches it once
//!   per change; its settings go to `settings.json`; opening a link and copying text go through
//!   the active window. It has no project.
//!
//! [`InstanceRole::Service`]: flux_plugin::runtime::InstanceRole::Service

/// The structs, one per file.
mod structs {
    pub(super) mod global_services;
    pub(super) mod helper_downloads;
    pub(super) mod service;
    pub(super) mod service_registry;
    pub(super) mod version;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod downloads;
    mod global_services;
    mod helper_downloads;
    pub(super) mod lifecycle;
    mod plugin_host;
    pub(super) mod registry;
    pub(super) mod service_registry;
    mod version;
}

pub(crate) use implementations::downloads::helper_progress;
pub use implementations::lifecycle::ensure_started;
pub use implementations::lifecycle::init;
pub use implementations::lifecycle::send_to;
use implementations::lifecycle::services;
pub(crate) use implementations::lifecycle::window_started;
use implementations::registry::{active_store, all_stores};
pub use implementations::registry::{
    broadcast_agents_changed, running_tool_services, service_entry, stop_reason,
};
pub(crate) use implementations::registry::{log_line, settings_changed, stop};
use structs::global_services::GlobalServices;
use structs::helper_downloads::HelperDownloads;
use structs::service::Service;
pub use structs::service_registry::PluginServices;
use structs::version::Version;

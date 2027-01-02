//! Plugins without UI (stage 8, ADR-029): WebAssembly components of the `flux:plugin` world
//! (`wit/v0.6/flux-plugin.wit`; plugins built for 0.2 — `wit/v0.2`, for 0.3 and 0.4 —
//! `wit/v0.3`, for 0.5 — `wit/v0.5`, [`compat`]) run by wasmtime, each on its own thread.
//!
//! - [`manifest`] — `flux-plugin.toml`: who the plugin is, its permissions and what it adds
//!   (commands, tool windows, status bar items, settings; with 8.3 — languages, grammars, language
//!   servers, color themes, file icons, without code).
//! - [`catalog`] — the catalog (Marketplace, stage 8.3): the index of published plugins, packages,
//!   updates, suggestions for files.
//! - [`registry`] — where plugins come from: bundled into Flux, installed, under development.
//! - [`install`] — installing from disk and removing.
//! - [`runtime`] — an instance of a plugin: its thread, calls into it, its calls to the window
//!   ([`runtime::PluginMessage`]); limits on time and memory; the sandbox. `host` answers the
//!   API's functions on the plugin's side of the thread: what needs the window becomes a message,
//!   the rest (the network, the server, programs, timers, secrets) is done right there.
//! - [`plugin_services`] — the plugins' services (API 0.5): messages between a plugin's instance
//!   for the whole app and its windows' instances, thread to thread.
//! - [`helper_programs`] — the plugins' own programs (API 0.5): downloaded, checked, kept.
//! - [`claude_remote`] — Claude for remote work (API 0.6): the calls a plugin makes on every
//!   Claude session of Flux, as plain values for the app, and the events the app posts to the
//!   instances that watch.
//! - [`secrets`] — the plugins' secrets, kept by Flux encrypted.
//! - [`api`] — the types of the WIT interfaces, shared with the window.
//! - [`log`], [`locales`], [`dev`], [`paths`] — the plugin's log, its translations, building a
//!   plugin under development, where everything lives on disk.

/// Contracts: the types of the WIT interfaces, and the calls, events and values the window and the
/// app exchange with plugins.
pub mod api;
/// Data and decisions without I/O: the manifest, the registry, automations, Claude for remote
/// work, the services' messages, the WIT bindings, the API's versions and their compatibility.
mod model {
    pub mod automation;
    pub(crate) mod bindings;
    pub mod claude_remote;
    pub(crate) mod compat;
    pub mod locales;
    pub mod manifest;
    pub mod memory;
    pub mod registry;
    pub mod services;
    pub(crate) mod versions;
}
/// The outside world: the instance's thread and the API's host calls, the catalog, installing,
/// building, the helpers' programs, secrets, the log and the folders on disk.
mod services {
    pub mod catalog;
    pub(crate) mod compiled;
    pub mod dev;
    pub mod helper_programs;
    pub(crate) mod host;
    pub mod install;
    pub mod log;
    pub mod paths;
    pub(crate) mod plugin_secrets;
    pub mod runtime;
    pub(crate) mod secrets;
    /// The runtime against a real component: the probe plugin.
    #[cfg(test)]
    pub(crate) mod tests;
}

use model::compat;
pub use model::services as plugin_services;
pub use model::{automation, claude_remote, locales, manifest, memory, registry};
#[cfg(test)]
pub(crate) use services::tests;
pub use services::{catalog, dev, helper_programs, install, log, paths, runtime};
use services::{compiled, host, secrets};

/// The user's login shell environment (a terminal's `PATH`), read once per process.
pub use host::login_env;
pub use model::versions::{API_VERSION, SUPPORTED_API_VERSIONS, supports_api, wit_version};
pub use services::plugin_secrets::{agent_api_key, plugin_secret, set_agent_api_key, set_plugin_secret};

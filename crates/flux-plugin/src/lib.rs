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
//! - [`services`] — the plugins' services (API 0.5): messages between a plugin's instance for the
//!   whole app and its windows' instances, thread to thread.
//! - [`helpers`] — the plugins' own programs (API 0.5): downloaded, checked, kept.
//! - [`claude_remote`] — Claude for remote work (API 0.6): the calls a plugin makes on every
//!   Claude session of Flux, as plain values for the app, and the events the app posts to the
//!   instances that watch.
//! - [`secrets`] — the plugins' secrets, kept by Flux encrypted.
//! - [`api`] — the types of the WIT interfaces, shared with the window.
//! - [`log`], [`locales`], [`dev`], [`paths`] — the plugin's log, its translations, building a
//!   plugin under development, where everything lives on disk.

pub mod api;
pub mod automation;
pub mod catalog;
pub mod claude_remote;
pub(crate) mod compat;
mod compiled;
pub mod dev;
pub mod helpers;
mod host;
pub mod install;
pub mod locales;
pub mod log;
pub mod manifest;
pub mod memory;
pub mod paths;
pub mod registry;
pub mod runtime;
pub(crate) mod secrets;
pub mod services;
#[cfg(test)]
pub(crate) mod tests;

/// The user's login shell environment (a terminal's `PATH`), read once per process.
pub use host::login_env;

/// The version of the plugin API a manifest names in `api`: what plugins are built for now (the
/// SDK, the template). API 0.4 added keys of the manifest only — a language's `injections` and
/// `file-patterns` — so its components are built with the 0.3 interfaces (`flux:plugin@0.3.0`,
/// [`wit_version`]); 0.5 (FluxGram) added the service, helpers, pictures, the conversation, tabs,
/// the file dialog and tools; 0.6 (the bot) — remote work, the computer's sleep and screen lock,
/// the actions at a session in the pult, tasks between plugins; 0.7 (multi-agent) — `agents`,
/// `agent.new-session` with agent choice, `agent-remote` with per-agent limits/region and context
/// usage, `[[agent-actions]]`, `{agent}` substitution in manifest titles, and `agent` record field;
/// 0.8 (automations) — `automation` (`[[triggers]]`, `emit`, `subscriptions`, `triggers-changed`,
/// `automations` remote control permission), `target-arg` / `foreign-text` on `[[tools]]`, and
/// service-role tool calls; 0.9 (chat automations) — `automation.emit-scoped` (open / bound /
/// private events), `automation.set-targets`, `tools.call-grants`, private approvals resolved by
/// the plugin they were delivered to, and `target-field` / `target-title` on `[[triggers]]`;
/// 0.10 (offline media & vision) — `media` (16 kHz PCM audio decode, video storyboard collages,
/// image resizing), `automation.emit-scoped-with-media`, `tools.respond-with-images`, and
/// `ui.conversation-transcript` / `conversation-transcript-clear`;
/// 0.11 — generated images for remote agent sessions (`agent-images`).
pub const API_VERSION: &str = "0.11";

/// The versions this Flux runs, oldest first: a plugin built for an older one keeps working (its
/// calls are answered through `wit/v0.2` through `wit/v0.10`), and a plugin
/// without code (a language, a theme) names any of them.
pub const SUPPORTED_API_VERSIONS: &[&str] = &[
    "0.2",
    "0.3",
    "0.4",
    "0.5",
    "0.6",
    "0.7",
    "0.8",
    "0.9",
    "0.10",
    API_VERSION,
];

/// This Flux runs plugins built for `api`.
pub fn supports_api(api: &str) -> bool {
    SUPPORTED_API_VERSIONS.contains(&api)
}

/// The version of the interfaces (`wit/v…`) the component of a plugin built for `api` imports:
/// API 0.4 changed only the manifest, its components are built with the 0.3 interfaces.
pub fn wit_version(api: &str) -> &str {
    match api {
        "0.4" => "0.3",
        other => other,
    }
}

/// A plugin's secret, as its `secrets.get` reads it: Settings keeps a plugin's `secret` settings
/// there (API 0.3). It may wait for another Flux writing them — call it off the UI thread.
pub fn plugin_secret(plugin: &str, key: &str) -> Result<Option<String>, String> {
    secrets::get(&secrets::service(plugin), key)
}

/// Saves a plugin's secret (none removes it), as its `secrets.set` does.
pub fn set_plugin_secret(plugin: &str, key: &str, value: Option<&str>) -> Result<(), String> {
    let service = secrets::service(plugin);
    match value {
        Some(value) => secrets::set(&service, key, value),
        None => secrets::delete(&service, key),
    }
}

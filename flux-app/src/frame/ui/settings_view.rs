//! Settings (⌘, or the gear at the bottom of the launchpad): an overlay window with sections on the
//! left.
//! - System Settings (part 10.1): reopening the projects on startup, and where another project
//!   opens — a new window, this one, or ask (JetBrains: Appearance & Behavior → System Settings).
//! - Updates (part 10.8): this version and its channel, Check Now, checking by itself, the channel
//!   ([`crate::app::update_settings`]).
//! - Editor (part 10.5): soft wraps ([`crate::editor::settings`]).
//! - Language Servers: automatic installation on or off, and every server Flux knows with where it
//!   comes from; those Flux installed can be updated and deleted, missing ones installed. Each can
//!   be turned off, and "Configure…" opens its key in `settings.json` (part 10.5,
//!   [`crate::editor::lsp::settings`]).
//! - Version Control: how Update Project (⌘T) brings incoming commits into the current branch —
//!   merge, rebase, or ask every time (the question's "Don't show again" sets it).
//! - Notifications: Do Not Disturb, and for every group (plugins' too) how its notifications show —
//!   a card, a sticky card, the journal only, or nothing (JetBrains: Settings → Notifications).
//! - Plugins: the plugin manager ([`crate::plugins::manager`]); under it, a page of every plugin that
//!   is on and has settings ([`crate::plugins::settings`]).
//! - Claude Code: on or off, the country check (part «Флаг страны»: the switch, the blocked
//!   countries, where the network sees this Mac now — [`crate::base::region_guard`]), the `claude`
//!   executable (found or chosen), its version and account, the defaults of new sessions, the
//!   chat's switches, more arguments for the CLI.
//! - About: the version with the commit it is built from, macOS and the computer, the license, the
//!   developer, the source code; Report a Bug… and Copy — the facts for a report, as JetBrains' Copy
//!   and Close (part 10.6, [`crate::app::feedback`]). «About Flux» in the app menu ([`About`]) opens
//!   Settings on this section.
//! - Memory (release 0.9.0), after About: the memory report and the status bar's memory
//!   ([`crate::app::memory_settings`]); Help → Memory Report opens Settings on it.

/// The enums, one per file.
mod enums {
    pub(super) mod job;
}
/// The structs, one per file.
mod structs {
    pub(super) mod handles;
    pub(super) mod server_row;
    pub(super) mod settings_view;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod about;
    mod agent_country;
    mod agent_detail;
    mod agents;
    pub(super) mod components;
    pub(super) mod key_bindings;
    mod language_servers;
    mod notifications;
    pub(super) mod overlay;
    mod plugins;
    mod section;
    pub(super) mod servers;
    mod settings_view;
    mod sidebar;
    mod system;
    mod version_control;
}

use enums::job::Job;
use implementations::components::{logo_tile, plain, section_header};
pub(crate) use implementations::key_bindings::{About, Dismiss, Toggle, init};
use implementations::overlay::open_in_active_window;
pub(crate) use implementations::overlay::{is_open, open, open_plugin, toggle};
use implementations::servers::server_rows;
use structs::handles::Handles;
use structs::server_row::ServerRow;
pub(crate) use structs::settings_view::SettingsView;

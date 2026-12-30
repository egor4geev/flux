//! Settings (⌘, or the gear in the title bar): a window over the workspace, the pages by groups on the left.
//!
//! **A page is declared once, in its own file** (`implementations/<page>.rs`, its `page()`), and listed in
//! `implementations/pages.rs`. A [`Page`] says what it is called, its group and icon, how it is drawn
//! ([`Body`]: by the window or by a view of its own), what [parameters](crate::base::params) it has and what
//! else the search finds on it. The sidebar and the window know nothing of a page besides that: the search
//! ([`crate::frame::model::settings_view::find`]), the changed parameters, the reset and the links to a place
//! are made from it. An agent's
//! page and a plugin's are made for each agent and each plugin with settings.
//!
//! - Appearance, Interface, File Icons: [`crate::frame::appearance_settings`].
//! - Landscape, Panels, Diagnostics (release 0.10.0).
//! - System Settings (part 10.1): reopening the projects on startup, and where another project
//!   opens — a new window, this one, or ask (JetBrains: Appearance & Behavior → System Settings).
//! - Notifications: Do Not Disturb, and for every group (plugins' too) how its notifications show —
//!   a card, a sticky card, the journal only, or nothing (JetBrains: Settings → Notifications).
//! - Agents: the default one, what all of them share; a page per agent — on or off, its executable (found or
//!   chosen), version and account, the defaults of new sessions, the country check (part «Флаг страны»:
//!   the switch, the blocked countries, where the network sees this Mac now —
//!   [`crate::base::region_guard`]), the proxy, more arguments for the CLI.
//! - Boards (release 0.12.0): one list of always allowed sites for every board, or a list per board
//!   ([`flux_board::SharedSites`]).
//! - Editor (part 10.5): soft wraps ([`crate::editor::settings`]).
//! - Language Servers: automatic installation on or off, and every server Flux knows with where it
//!   comes from; those Flux installed can be updated and deleted, missing ones installed. Each can
//!   be turned off, and "Configure…" opens its key in `settings.json` (part 10.5,
//!   [`crate::editor::lsp::settings`]).
//! - Version Control: how Update Project (⌘T) brings incoming commits into the current branch —
//!   merge, rebase, or ask every time (the question's "Don't show again" sets it).
//! - Plugins: the plugin manager ([`crate::plugins::manager`]); under it, a page of every plugin that
//!   is on and has settings ([`crate::plugins::settings`]).
//! - Updates (part 10.8): this version and its channel, Check Now, checking by itself, the channel
//!   ([`crate::app::update_settings`]).
//! - About: the version with the commit it is built from, macOS and the computer, the license, the
//!   developer, the source code; Report a Bug… and Copy — the facts for a report, as JetBrains' Copy
//!   and Close (part 10.6, [`crate::app::feedback`]). «About Flux» in the app menu ([`About`]) opens
//!   Settings on this page.
//! - Memory (release 0.9.0): the memory report and the status bar's memory
//!   ([`crate::app::memory_settings`]); Help → Memory Report opens Settings on it.

/// The enums, one per file.
mod enums {
    pub(super) mod agent_state;
    pub(super) mod badge;
    pub(super) mod body;
    pub(super) mod job;
    pub(super) mod page_icon;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_facts;
    pub(super) mod handles;
    pub(super) mod page;
    pub(super) mod remembered;
    pub(super) mod server_row;
    pub(super) mod settings_view;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod about;
    mod agent_country;
    mod agent_detail;
    mod agent_facts;
    mod agent_hero;
    mod agent_params;
    mod agent_parts;
    mod agent_rows;
    pub(super) mod agent_source;
    mod agent_state;
    mod agents;
    mod appearance;
    mod boards;
    pub(super) mod components;
    mod diagnostics;
    mod editor;
    pub(super) mod frame;
    mod interface;
    pub(super) mod key_bindings;
    mod landscape;
    mod language_servers;
    pub(super) mod listed;
    mod memory;
    pub(super) mod navigation;
    mod notifications;
    pub(super) mod overlay;
    mod page;
    mod page_icon;
    mod pages;
    mod panels;
    mod plugins;
    mod remembered;
    mod reset;
    mod section;
    pub(super) mod servers;
    mod settings_view;
    mod shared_params;
    mod sidebar;
    pub(super) mod system;
    mod updates;
    mod version_control;
}

use enums::agent_state::AgentState;
use enums::badge::Badge;
use enums::body::Body;
use enums::job::Job;
use enums::page_icon::PageIcon;
pub(crate) use implementations::agent_source::in_order;
#[cfg(feature = "scenario")]
pub(crate) use implementations::agent_source::invented_state;
use implementations::components::logo_tile;
pub(crate) use implementations::key_bindings::{About, Dismiss, Toggle, init};
use implementations::key_bindings::{Find, FoldGroup, NextRow, OpenRow, PreviousRow, UnfoldGroup};
use implementations::overlay::open_in_active_window;
pub(crate) use implementations::overlay::{is_open, open, open_at, open_plugin, toggle};
use implementations::servers::server_rows;
pub(crate) use implementations::system::language_param;
use structs::agent_facts::AgentFacts;
use structs::handles::Handles;
use structs::page::Page;
use structs::remembered::Remembered;
use structs::server_row::ServerRow;
pub(crate) use structs::settings_view::SettingsView;

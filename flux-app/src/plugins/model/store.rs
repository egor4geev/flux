//! The window's plugins (stage 8, ADR-029): the hub between `flux-plugin`'s instances and the
//! window. It knows the plugins (bundled, installed, under development) and which of them are on,
//! starts and stops their instances, carries their calls out (notifications, questions, documents,
//! tool windows, status bar items) and tells them what happens in the window (events).
//!
//! What a plugin adds comes from its manifest: commands go to the palette ([`RunCommand`] with the
//! plugin's keys), tool windows to the island on the right with an icon in the launchpad
//! ([`ToolKey`], [`crate::plugins::view::PluginView`]), status bar items to the status bar, settings
//! to Settings ([`crate::plugins::settings`]); Settings → Plugins ([`crate::plugins::manager`]) turns
//! plugins on and off, installs and removes them.
//!
//! An instance runs on its own thread; its calls come back as messages to [`PluginStore`] and are
//! carried out on the window's thread: those about the store's own state (views, status items,
//! notifications) by the store, those that need the window (questions, documents, and the 0.2
//! interfaces of [`crate::plugins::calls`]) by [`handle_call`].
//!
//! Part 8.2: a command gets its context (where it was run from, the active document and its
//! selections, the files of a menu — [`CommandOrigin`]); the problems a plugin publishes (a linter)
//! are kept here by plugin and file and put into the file's document under the plugin's own owner
//! ([`crate::editor::diagnostics::plugin_owner`]) — now, when the file is opened later, when the plugin
//! stops (they go); `git-changed` and `diagnostics-changed` come from the window's Git and language
//! servers ([`PluginStore::set_window_parts`]). A plugin that stops by itself keeps its tool windows (they say it stopped and
//! offer a restart) and gets a notification with Restart, Disable and Details; a plugin under
//! development is built with cargo before it starts and reloaded when its component changes.

/// The enums, one per file.
mod enums {
    pub(super) mod follow;
    pub(super) mod pending_question;
}
/// The structs, one per file.
mod structs {
    pub(super) mod bound_keys;
    pub(super) mod command_origin;
    pub(super) mod open_reply;
    pub(super) mod plugin_state;
    pub(super) mod plugin_store;
    pub(super) mod plugins_changed;
    pub(super) mod status_item;
    pub(super) mod tool_window;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod bound_keys;
    pub(super) mod changes;
    mod command_origin;
    pub(super) mod editor_requests;
    pub(super) mod key_bindings;
    mod open_reply;
    pub(super) mod plugin_details;
    mod plugin_state;
    pub(super) mod plugin_store;
    mod plugins_changed;
    pub(super) mod registration;
    pub(super) mod status_items;
    mod tool_window;
    pub(super) mod workspace_requests;
}

pub(crate) use crate::plugins::actions::{
    DisablePlugin, RestartPlugin, RunCommand, ShowStopDetails, ToggleToolWindow,
};
pub(crate) use crate::plugins::api::{
    PaletteCommand, PaletteToolWindow, PluginStatus, PluginStoreEvent, ToolKey,
};
use enums::follow::Follow;
pub(crate) use enums::pending_question::PendingQuestion;
pub use implementations::changes::changed_everywhere;
use implementations::changes::{changes_generation, follow};
pub(crate) use implementations::editor_requests::*;
use implementations::key_bindings::bind_plugin_keys;
use implementations::plugin_details::{
    building_view, declarative_files, plugin_notification, stopped_view, unavailable_view,
    undeclared,
};
pub(crate) use implementations::plugin_details::{path_text, settings_values, tab_name};
use implementations::plugin_store::RESTART_ELEMENT;
pub use implementations::registration::init;
pub(crate) use implementations::registration::{InstallFromDisk, OpenManager, ReloadDevPlugins};
pub(crate) use implementations::status_items::status_bar_items;
pub use implementations::workspace_requests::workspace_actions;
pub(crate) use implementations::workspace_requests::{ask_pending, handle_call};
use structs::bound_keys::BoundKeys;
pub use structs::command_origin::CommandOrigin;
use structs::open_reply::OpenReply;
pub use structs::plugin_state::PluginState;
pub use structs::plugin_store::PluginStore;
use structs::plugins_changed::PluginsChanged;
pub use structs::status_item::StatusItem;
pub use structs::tool_window::ToolWindow;

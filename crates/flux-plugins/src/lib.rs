//! Plugins in a project window, from the catalog, installation and settings to the services and tools they provide.
//! The plugin store handles their calls and events, and the views, dialogs and conversations show their content.
//!
//! By layers: what other domains get (`api`), the actions with fields (`actions`), the store and logic without a
//! window (`model`), the views and FluxGram's conversation (`ui`), and the host's side of the plugins' calls
//! (`services`).

/// The plugins' actions with fields: a command, a tool window, a stopped plugin, a form, a conversation.
pub mod actions;
/// The events of the plugins, their status, tool window keys, palette entries, menu targets, Claude's tools.
pub mod api;
/// State and decisions: the store, Claude's tools, the context menus, the emoji, a message's markup and feed layout, conversation media playback, panel sections and grid, plugin view state and layout, manager rows and labels, settings rows and values, the catalog index and installs.
mod model {
    pub mod catalog;
    pub mod conversation {
        pub mod markup;
        pub(crate) mod media;
        pub(crate) mod panel;
        pub(crate) mod view;
    }
    pub mod emoji;
    pub(crate) mod manager;
    pub mod menus;
    pub(crate) mod settings;
    pub mod store;
    pub mod tools;
    pub(crate) mod view;
}
/// Views and elements: a plugin's view, the manager, catalog, settings, forms, dialogs, status items, FluxGram's conversation.
mod ui {
    pub mod catalog;
    pub mod conversation {
        pub mod keyboard;
        pub mod media;
        pub mod panel;
        pub mod pinned;
        pub mod poll;
        pub mod reactions;
        pub mod selecting;
        pub mod suggest;
        pub mod view;
        pub mod viewer;
    }
    pub mod dialog;
    pub mod form;
    pub mod gallery;
    pub mod manager;
    pub mod picker;
    pub mod qr;
    pub mod settings;
    pub(crate) mod store;
    pub mod suggestions;
    pub mod view;
}
/// Plugin services, Git and diagnostic queries, media, catalog downloads and the bundled plugins.
mod services {
    pub(crate) mod catalog;
    pub(crate) mod conversation {
        pub(crate) mod media;
        pub(crate) mod view;
    }
    pub mod bundled;
    pub mod calls;
    pub(crate) mod emoji;
    pub(crate) mod manager;
    pub mod plugin_services;
    pub(crate) mod store;
}

pub use api::{BuildInput, PluginHost, PluginReport, ProjectReply};
pub use services::calls;
/// The Marketplace (stage 8.3): the catalog's plugins in Settings → Plugins, as the Marketplace tab
/// of JetBrains IDEs — search, categories, details, Install and Update.
///
/// The catalog's index lives in [`Catalog`] for the whole process: read from the disk cache on first
/// use, then from the catalog ([`fetch`]) — the Marketplace, the updates at start
/// (the project window) and the suggestions above the editor ([`crate::suggestions`])
/// all look at it. Installing from the catalog ([`install`]) downloads the package, checks its
/// SHA-256, asks the question about the plugin's permissions (an update only when it asks for
/// more than the installed version) and installs it as a plugin from disk is installed; the
/// progress is drawn where the install was started from.
///
/// [`Catalog`]: crate::model::catalog::Catalog
/// [`fetch`]: crate::model::catalog::fetch
/// [`install`]: crate::ui::catalog::install
pub mod catalog {
    pub use super::model::catalog::{
        Catalog, InstallProgress, cancel, ensure_fresh, error, fetch, index, is_fresh, is_loading,
        peek, progress, updates,
    };
    pub use super::model::catalog::{count_in, update_count};
    pub(crate) use super::ui::catalog::PluginCatalog;
    pub use super::ui::catalog::entry_icon;
    pub use super::ui::catalog::{install, install_quietly};
}

/// A plugin's conversation (API 0.5, FluxGram part 1): the `conversation` element of a tool
/// window — a message feed with a field, as a chat.
pub(crate) mod conversation {
    pub(crate) use super::services::conversation::view::blurred_preview;
    pub(crate) use super::ui::conversation::view::{
        Conversation, ConversationEvent, init, render_avatar, render_picture,
    };
    pub(crate) use super::ui::conversation::view::{open_with_system, reveal_path};
}

/// A plugin's tool window and the text and colors shared with its picker.
pub mod view {
    pub(crate) use super::model::view::single_line;
    pub(crate) use super::ui::view::{Chrome, FocusNextField, FocusPreviousField, tone_color};
    pub use super::ui::view::{PluginView, PluginViewEvent, init};
}

/// The plugin manager page and the details shared with the catalog.
pub mod manager {
    pub(crate) use super::model::manager::ContributionNames;
    pub use super::model::manager::manager_params;
    pub(crate) use super::ui::manager::{
        INSTALL, code_text, contribution_sections, contributions_list, facts_view,
        install_question, permissions_view, theme_samples,
    };
    pub use super::ui::manager::{
        PluginManager, PluginManagerEvent, init, install_from_disk, manager_extras,
    };
}

/// A plugin's settings page and the updates sent by the plugin.
pub mod settings {
    pub use super::model::settings::plugin_params;
    pub(crate) use super::model::settings::set_from_plugin;
    pub use super::ui::settings::{PluginSettingsPage, init};
}

pub(crate) use crate::media::pictures as images;
pub(crate) use model::emoji;
pub use model::store::*;
pub use model::{menus, tools};

pub use services::{bundled, plugin_services};
pub use ui::store::*;
pub use ui::{dialog, form, picker, suggestions};
pub(crate) use ui::{gallery, qr};

use flux_agents as agents;
use flux_base as base;
use flux_base::i18n;
use flux_editor as editor;
use flux_git_ui as git;
use flux_media_ui as media;

//! Plugins in a project window, from the catalog, installation and settings to the services and tools they provide.
//! The plugin store handles their calls and events, and the views, dialogs and conversations show their content.
//!
//! By layers: what other domains get (`api`), the actions with fields (`actions`), the store and logic without a
//! window (`model`), the views and FluxGram's conversation (`ui`), and the host's side of the plugins' calls
//! (`services`).

/// The plugins' actions with fields: a command, a tool window, a stopped plugin, a form, a conversation.
pub(crate) mod actions;
/// The events of the plugins, their status, tool window keys, palette entries, menu targets, Claude's tools.
pub(crate) mod api;
/// State and decisions: the store, Claude's tools, the context menus, the emoji, a message's markup and feed layout, conversation media playback, panel sections and grid, plugin view state and layout, manager rows and labels, settings rows and values, the catalog index and installs.
mod model {
    pub(crate) mod catalog;
    pub(crate) mod conversation {
        pub(crate) mod markup;
        pub(in crate::plugins) mod media;
        pub(in crate::plugins) mod panel;
        pub(in crate::plugins) mod view;
    }
    pub(crate) mod emoji;
    pub(in crate::plugins) mod manager;
    pub(crate) mod menus;
    pub(in crate::plugins) mod settings;
    pub(crate) mod store;
    pub(crate) mod tools;
    pub(in crate::plugins) mod view;
}
/// Views and elements: a plugin's view, the manager, catalog, settings, forms, dialogs, window calls, store requests and status items, FluxGram's conversation.
mod ui {
    pub(in crate::plugins) mod calls;
    pub(crate) mod catalog;
    pub(crate) mod conversation {
        pub(crate) mod keyboard;
        pub(crate) mod media;
        pub(crate) mod panel;
        pub(crate) mod pinned;
        pub(crate) mod poll;
        pub(crate) mod reactions;
        pub(crate) mod selecting;
        pub(crate) mod suggest;
        pub(crate) mod view;
    }
    pub(crate) mod dialog;
    pub(crate) mod form;
    pub(crate) mod gallery;
    pub(crate) mod manager;
    pub(crate) mod picker;
    pub(crate) mod qr;
    pub(crate) mod settings;
    pub(in crate::plugins) mod store;
    pub(crate) mod suggestions;
    pub(crate) mod view;
}
/// The host's side: the plugins' calls, processes, services, Git, tasks, terminals, updates, images, agents, conversation files, media decoding and playback, the store's file checks, manager logs, catalog downloads, recent emoji files and scenario inputs.
mod services {
    pub(in crate::plugins) mod catalog;
    pub(in crate::plugins) mod conversation {
        pub(in crate::plugins) mod media;
        pub(in crate::plugins) mod view;
    }
    pub(crate) mod agent_sessions;
    pub(crate) mod bundled;
    pub(in crate::plugins) mod calls;
    pub(in crate::plugins) mod emoji;
    pub(crate) mod git;
    pub(in crate::plugins) mod manager;
    pub(crate) mod plugin_services;
    pub(crate) mod review;
    pub(in crate::plugins) mod store;
    pub(crate) mod tasks;
    pub(crate) mod terminals;
    pub(crate) mod updates;
}

/// The calls of the plugin API that the window does the work of (part 8.2): Git, the problems,
/// closing a tab, the browser and the clipboard here; terminals ([`crate::plugins::terminals`]) and
/// proposals ([`crate::plugins::review`]) in their own modules; API 0.3 (part 10.3) — branches and
/// the commit template ([`crate::plugins::git`]), links ([`crate::base::links`]), Claude sessions
/// ([`crate::plugins::claude`]), contexts ([`crate::project::task_contexts`]), the settings page
/// ([`crate::plugins::settings`]). The plugin's thread waits for the
/// reply to the calls that return something ([`WindowReply`](flux_plugin::runtime::WindowReply)) — up to 10 s, so slow work (a diff,
/// reading files) runs in the background and replies from there; the window checks that a
/// terminal or a proposal is the plugin's own. Permissions are checked by `flux-plugin` before a
/// call comes here.
///
/// - Git: the repositories of the project (root, branch, HEAD, operation), the changed files of all
///   of them (absolute paths), a file's diff against HEAD (`git diff HEAD`; a file HEAD doesn't
///   have — all of it as new).
/// - Problems: what Flux knows ([`crate::editor::diagnostics::known_files`], shared with Flux's tools for
///   Claude): every open document's (its servers' and plugins'), what servers published for files
///   no editor shows, and plugins' for such files; positions are lines and character columns. A
///   plugin's own problems are kept by [`crate::plugins::PluginStore`].
/// - A tab closes only without unsaved changes: they are the user's to decide about.
pub(crate) mod calls {
    pub(crate) use super::services::calls::{git_state, to_editor_diagnostics};
    pub(crate) use super::ui::calls::window_call;
}

/// The Marketplace (stage 8.3): the catalog's plugins in Settings → Plugins, as the Marketplace tab
/// of JetBrains IDEs — search, categories, details, Install and Update.
///
/// The catalog's index lives in [`Catalog`] for the whole process: read from the disk cache on first
/// use, then from the catalog ([`fetch`]) — the Marketplace, the updates at start
/// ([`crate::plugins::updates`]) and the suggestions above the editor ([`crate::plugins::suggestions`])
/// all look at it. Installing from the catalog ([`install`]) downloads the package, checks its
/// SHA-256, asks the question about the plugin's permissions (an update only when it asks for
/// more than the installed version) and installs it as a plugin from disk is installed; the
/// progress is drawn where the install was started from.
///
/// [`Catalog`]: crate::plugins::model::catalog::Catalog
/// [`fetch`]: crate::plugins::model::catalog::fetch
/// [`install`]: crate::plugins::ui::catalog::install
pub(crate) mod catalog {
    pub(crate) use super::model::catalog::{
        Catalog, cancel, ensure_fresh, error, fetch, index, is_loading, peek, progress, updates,
    };
    pub(crate) use super::ui::catalog::{PluginCatalog, entry_icon, install, install_quietly};
}

/// A plugin's conversation (API 0.5, FluxGram part 1): the `conversation` element of a tool
/// window — a message feed with a field, as a chat.
pub(crate) mod conversation {
    pub(crate) use super::services::conversation::view::blurred_preview;
    pub(crate) use super::ui::conversation::view::{
        Conversation, ConversationEvent, init, open_with_system, render_avatar, render_picture,
        reveal_path,
    };
}

/// A plugin's tool window and the text and colors shared with its picker.
pub(crate) mod view {
    pub(crate) use super::model::view::single_line;
    pub(crate) use super::ui::view::{
        Chrome, FocusNextField, FocusPreviousField, PluginView, PluginViewEvent, init, tone_color,
    };
}

/// The plugin manager page and the details shared with the catalog.
pub(crate) mod manager {
    pub(crate) use super::model::manager::ContributionNames;
    pub(crate) use super::ui::manager::{
        INSTALL, PluginManager, PluginManagerEvent, code_text, contribution_sections,
        contributions_list, dot_separated, facts_view, init, install_from_disk, install_question,
        open, permissions_view,
    };
}

/// A plugin's settings page and the updates sent by the plugin.
pub(crate) mod settings {
    pub(crate) use super::model::settings::set_from_plugin;
    pub(crate) use super::ui::settings::{PluginSettingsPage, init, open};
}

pub(crate) use crate::media::pictures as images;
pub(crate) use model::store::*;
pub(crate) use model::{emoji, menus, tools};
pub(crate) use services::agent_sessions as claude;
pub(crate) use services::{bundled, git, plugin_services, review, tasks, terminals, updates};
pub(crate) use ui::store::*;
pub(crate) use ui::{dialog, form, gallery, picker, qr, suggestions};

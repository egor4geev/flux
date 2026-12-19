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
/// State and decisions: the store, Claude's tools, the context menus, the emoji, a message's markup and feed layout, conversation media playback, plugin view state and layout, manager rows and labels, settings rows and values.
mod model {
    pub(crate) mod conversation {
        pub(crate) mod markup;
        pub(in crate::plugins) mod media;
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
/// Views and elements: a plugin's view, the manager, catalog, settings, forms, dialogs, store requests and status items, FluxGram's conversation.
mod ui {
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
/// The host's side: the plugins' calls, processes, services, Git, tasks, terminals, updates, images, agents, conversation files, media decoding and playback, the store's file checks, manager logs and scenario inputs.
mod services {
    pub(in crate::plugins) mod conversation {
        pub(in crate::plugins) mod media;
        pub(in crate::plugins) mod view;
    }
    pub(crate) mod agent_sessions;
    pub(crate) mod bundled;
    pub(crate) mod calls;
    pub(crate) mod git;
    pub(crate) mod images;
    pub(in crate::plugins) mod manager;
    pub(crate) mod plugin_services;
    pub(crate) mod review;
    pub(in crate::plugins) mod store;
    pub(crate) mod tasks;
    pub(crate) mod terminals;
    pub(crate) mod updates;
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

pub(crate) use model::store::*;
pub(crate) use model::{emoji, menus, tools};
pub(crate) use services::agent_sessions as claude;
pub(crate) use services::{
    bundled, calls, git, images, plugin_services, review, tasks, terminals, updates,
};
pub(crate) use ui::store::*;
pub(crate) use ui::{catalog, dialog, form, gallery, picker, qr, suggestions};

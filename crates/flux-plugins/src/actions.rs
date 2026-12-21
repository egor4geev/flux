//! The plugins' actions with fields: a plugin's command, its tool window, the Restart, Disable and
//! Details of a stopped plugin, a form's dropdown option, and the menus of a conversation's
//! messages and its Send button. Their handlers live with the store, the form and the conversation.

use gpui::{Action, SharedString};

use crate::CommandOrigin;

/// Runs a plugin's command: the palette, its keys, the context menus, notification actions,
/// status bar items.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugins, no_json)]
pub struct RunCommand {
    pub plugin: SharedString,
    pub command: SharedString,
    /// Where it was run from, and the files a menu was opened on; none — the command's keys.
    pub origin: Option<CommandOrigin>,
}

/// Opens or hides a plugin's tool window: its launchpad icon, its keys.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugins, no_json)]
pub struct ToggleToolWindow {
    pub plugin: SharedString,
    pub window: SharedString,
}

/// Starts a stopped plugin again: the Restart of its notification.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugins, no_json)]
pub struct RestartPlugin(pub SharedString);

/// Turns a plugin off: the Disable of the notification about its stop.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugins, no_json)]
pub struct DisablePlugin(pub SharedString);

/// Why a plugin stopped, in a dialog with the whole story: the Details of its notification.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugins, no_json)]
pub struct ShowStopDetails(pub SharedString);

/// A dropdown's option was chosen: (the field, the option).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_form, no_json)]
pub struct ChooseOption {
    pub field: usize,
    pub option: usize,
}

/// "Select" in a message's menu (part 5): selecting messages starts with it.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct SelectMessage {
    pub(crate) message: String,
}

/// A plugin's action of a message, from its menu: with the selected part of the message's text
/// and where it starts, when the menu opened over a selection in it.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct ChooseAction {
    pub(crate) message: String,
    pub(crate) action: String,
    pub(crate) quote: Option<(String, u32)>,
}

/// One of the field's other ways to send (API 0.5, part 5), from the Send button's menu.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct SendWith {
    pub(crate) option: String,
}

/// Copy Text of a message's menu: the selected part of its text, when the menu opened over one.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct CopyText {
    pub(crate) message: String,
    pub(crate) selected: Option<String>,
}

/// Open, Show in Finder, Save As… of a downloaded picture or file (by the part's index).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct OpenPart {
    pub(crate) message: String,
    pub(crate) part: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct RevealPart {
    pub(crate) message: String,
    pub(crate) part: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(crate) struct SavePartAs {
    pub(crate) message: String,
    pub(crate) part: usize,
}

gpui::actions!(
    plugin_updates,
    [
        /// Reads the catalog and offers the updates of the installed plugins (the gear menu).
        CheckForUpdates,
        /// Updates every installed plugin the catalog has a newer version of (a notification's
        /// «Update»).
        UpdatePlugins,
        /// Settings → Plugins on the Installed tab, at the first plugin to update (a notification's
        /// «Show»).
        ShowPluginUpdates,
    ]
);

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::actions::{FocusEditor, Hide};

    #[test]
    fn moved_actions_keep_their_keymap_and_notification_names() {
        assert_eq!(Hide.name(), "notifications_panel::Hide");
        assert_eq!(FocusEditor.name(), "notifications_panel::FocusEditor");
        assert_eq!(CheckForUpdates.name(), "plugin_updates::CheckForUpdates");
        assert_eq!(UpdatePlugins.name(), "plugin_updates::UpdatePlugins");
        assert_eq!(
            ShowPluginUpdates.name(),
            "plugin_updates::ShowPluginUpdates"
        );
    }
}

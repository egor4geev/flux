//! The plugins' actions with fields: a plugin's command, its tool window, the Restart, Disable and
//! Details of a stopped plugin, a form's dropdown option, and the menus of a conversation's
//! messages and its Send button. Their handlers live with the store, the form and the conversation.

use gpui::{Action, SharedString};

use crate::plugins::CommandOrigin;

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
pub(in crate::plugins) struct SelectMessage {
    pub(in crate::plugins) message: String,
}

/// A plugin's action of a message, from its menu: with the selected part of the message's text
/// and where it starts, when the menu opened over a selection in it.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(in crate::plugins) struct ChooseAction {
    pub(in crate::plugins) message: String,
    pub(in crate::plugins) action: String,
    pub(in crate::plugins) quote: Option<(String, u32)>,
}

/// One of the field's other ways to send (API 0.5, part 5), from the Send button's menu.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(in crate::plugins) struct SendWith {
    pub(in crate::plugins) option: String,
}

/// Copy Text of a message's menu: the selected part of its text, when the menu opened over one.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(in crate::plugins) struct CopyText {
    pub(in crate::plugins) message: String,
    pub(in crate::plugins) selected: Option<String>,
}

/// Open, Show in Finder, Save As… of a downloaded picture or file (by the part's index).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(in crate::plugins) struct OpenPart {
    pub(in crate::plugins) message: String,
    pub(in crate::plugins) part: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(in crate::plugins) struct RevealPart {
    pub(in crate::plugins) message: String,
    pub(in crate::plugins) part: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = plugin_conversation, no_json)]
pub(in crate::plugins) struct SavePartAs {
    pub(in crate::plugins) message: String,
    pub(in crate::plugins) part: usize,
}

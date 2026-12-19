//! The editor's actions with fields: the language servers' Configure, Restart, Stop and Show Log,
//! named from notifications and the servers popup. Their handlers live with the servers' settings
//! and popup.

use gpui::Action;

use crate::editor::lsp::ServerKey;

/// "Configure…" of a server from a notification about it: `settings.json` at its key.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct ConfigureServer {
    pub name: String,
}

/// Restart (or start) a server: from its row, a notification.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct RestartServer(pub ServerKey);

/// Stop a server until it is started in the popup.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct StopServer(pub ServerKey);

/// "Show Log": the server's log in a tab.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = language_server, no_json)]
pub struct ShowServerLog(pub ServerKey);

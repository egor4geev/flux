//! The keys of the servers' popup and the window's actions.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, actions};

use crate::editor::actions::{RestartServer, ShowServerLog, StopServer};
use crate::editor::ui::lsp::status::{show_log, toggle};
use crate::workspace::Workspace;

// In the language servers' namespace: the palette shows it as "Language Server: Show Servers".
actions!(language_server, [ShowServers]);

actions!(
    lsp_servers_popup,
    [
        SelectNext,
        SelectPrevious,
        /// ↵: restart (or start) the selected server.
        Confirm,
        /// ⌘F2 (JetBrains' Stop): stop the selected server.
        StopSelected,
        /// ⌘,: "Configure…" of the selected server.
        ConfigureSelected,
        /// ⌘L: the selected server's log.
        LogSelected,
        Dismiss,
    ]
);

pub fn init(cx: &mut App) {
    let popup = Some("LspServersPopup");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, popup),
            KeyBinding::new("up", SelectPrevious, popup),
            KeyBinding::new("ctrl-n", SelectNext, popup),
            KeyBinding::new("ctrl-p", SelectPrevious, popup),
            KeyBinding::new("enter", Confirm, popup),
            KeyBinding::new("cmd-f2", StopSelected, popup),
            KeyBinding::new("cmd-,", ConfigureSelected, popup),
            KeyBinding::new("cmd-l", LogSelected, popup),
            KeyBinding::new("escape", Dismiss, popup),
        ],
    );
}

/// The window-level actions: the popup from the palette or the status item, and the actions of
/// the rows and the notifications ("Configure…" is [`ConfigureServer`], handled by
/// [`crate::editor::lsp::settings`] for any window).
///
/// [`ConfigureServer`]: crate::editor::actions::ConfigureServer
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|workspace, _: &ShowServers, window, cx| toggle(workspace, window, cx)),
    )
    .on_action(cx.listener(|workspace, action: &RestartServer, _, cx| {
        let key = action.0.clone();
        workspace
            .lsp
            .update(cx, |store, cx| store.restart_key(&key, cx))
    }))
    .on_action(cx.listener(|workspace, action: &StopServer, _, cx| {
        let key = action.0.clone();
        workspace
            .lsp
            .update(cx, |store, cx| store.stop_key(&key, cx))
    }))
    .on_action(
        cx.listener(|workspace, action: &ShowServerLog, window, cx| {
            show_log(workspace, &action.0, window, cx)
        }),
    )
}

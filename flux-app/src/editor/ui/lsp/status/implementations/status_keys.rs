//! The keys of the servers' popup.

use gpui::{App, KeyBinding, actions};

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

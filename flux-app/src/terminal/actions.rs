//! The terminal's actions and their keys: a terminal's (copy, paste, scrolling), a tab's panes,
//! and the panel's. Their handlers live with the views.

use gpui::{App, KeyBinding, NoAction, actions};

use crate::base::find_bar;
use crate::base::keymap::KeyOs;
use crate::terminal::model::input::program_keys;

actions!(
    terminal,
    [
        Copy,
        Paste,
        SelectAll,
        Clear,
        ScrollPageUp,
        ScrollPageDown,
        ScrollToTop,
        ScrollToBottom,
    ]
);

actions!(
    terminal,
    [
        SplitRight,
        SplitDown,
        ClosePane,
        FocusNextPane,
        FocusPreviousPane,
    ]
);

actions!(
    terminal,
    [
        NewTerminal,
        TogglePanel,
        HidePanel,
        MoveToEditor,
        MoveToPanel
    ]
);

// Commands of the panel's tabs (their menu).
actions!(terminal, [CloseTab, CloseOtherTabs]);

/// Binds the terminal's keys: a terminal's, a tab's panes', the panel's.
pub(crate) fn init(cx: &mut App) {
    // A terminal: copy, paste, scrolling, and the keys left to its program.
    let context = Some("Terminal");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-c", Copy, context),
            KeyBinding::new("cmd-v", Paste, context),
            KeyBinding::new("cmd-a", SelectAll, context),
            KeyBinding::new("cmd-k", Clear, context),
            KeyBinding::new("shift-pageup", ScrollPageUp, context),
            KeyBinding::new("shift-pagedown", ScrollPageDown, context),
            KeyBinding::new("cmd-home", ScrollToTop, context),
            KeyBinding::new("cmd-end", ScrollToBottom, context),
        ],
    );
    // These are the system's keys already.
    let os = KeyOs::current();
    cx.bind_keys(
        program_keys(os)
            .iter()
            .map(|keys| KeyBinding::new(keys, NoAction, context)),
    );
    if os == KeyOs::Windows {
        cx.bind_keys([KeyBinding::new("ctrl-shift-f", find_bar::Deploy, context)]);
    }
    // A tab's panes: splits and focus.
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-d", SplitRight, context),
            KeyBinding::new("cmd-shift-d", SplitDown, context),
            KeyBinding::new("cmd-w", ClosePane, context),
            // As "Goto Next Splitter" in JetBrains IDEs.
            KeyBinding::new("alt-tab", FocusNextPane, context),
            KeyBinding::new("alt-shift-tab", FocusPreviousPane, context),
        ],
    );
    // The panel: a new terminal, showing and hiding it.
    let workspace = Some("Workspace");
    crate::base::keymap::bind_keys(
        cx,
        [
            // As in JetBrains IDEs: ⌘T is a new terminal in a terminal; elsewhere it is Update Project
            // (`git`).
            KeyBinding::new("cmd-t", NewTerminal, Some("Terminal")),
            // As the Terminal tool window in JetBrains IDEs.
            KeyBinding::new("alt-f12", TogglePanel, workspace),
            KeyBinding::new("shift-escape", HidePanel, Some("Terminal")),
        ],
    );
}

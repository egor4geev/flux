//! The keys of the stash panel and dialog.

use gpui::{App, KeyBinding, actions};

// The list (context "StashList").
actions!(
    stash_panel,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        Expand,
        Collapse,
        /// ↵: to the files of the selected stash.
        Open,
        /// The diff of the chosen file in a tab.
        ShowFileDiff,
        /// Applies the selected stash and keeps it.
        Apply,
        /// Applies the selected stash and drops it.
        Pop,
        /// A new branch from the selected stash.
        UnstashAsBranch,
        /// Drops the selected stash, after a question.
        Drop,
        /// Drops every stash of the selected stash's repository, after a question.
        Clear,
        Refresh,
        ShowContextMenu,
        Cancel,
    ]
);

// The Stash Changes dialog (context "StashDialog"): ↑↓ choose the repository.
actions!(stash_dialog, [Confirm, Dismiss, NextRepo, PreviousRepo]);

pub fn init(cx: &mut App) {
    let list = Some("StashList");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, list),
            KeyBinding::new("up", SelectPrevious, list),
            KeyBinding::new("home", SelectFirst, list),
            KeyBinding::new("end", SelectLast, list),
            KeyBinding::new("right", Expand, list),
            KeyBinding::new("left", Collapse, list),
            KeyBinding::new("enter", Open, list),
            // As Delete in the Stash tab of JetBrains IDEs.
            KeyBinding::new("backspace", Drop, list),
            KeyBinding::new("delete", Drop, list),
            KeyBinding::new("cmd-backspace", Drop, list),
            KeyBinding::new("shift-f10", ShowContextMenu, list),
            KeyBinding::new("escape", Cancel, list),
        ],
    );
    let dialog = Some("StashDialog");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, dialog),
            KeyBinding::new("escape", Dismiss, dialog),
            KeyBinding::new("down", NextRepo, dialog),
            KeyBinding::new("up", PreviousRepo, dialog),
        ],
    );
}

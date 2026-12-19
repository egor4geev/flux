use gpui::{App, KeyBinding, actions};

use crate::flows::view::{groups, list_menu};

actions!(
    flows,
    [
        /// ⇧⌘2 (Windows: Alt+Shift+2): toggles the full-content Automations workspace mode.
        Toggle,
        /// Opens the Automations view without closing it if already open (notifications).
        Open,
        /// ⌘Z (Windows: Ctrl+Z): undoes the last workflow graph edit.
        Undo,
        /// ⇧⌘Z (Windows: Ctrl+Shift+Z): redoes an undone workflow graph edit.
        Redo,
        /// Backspace / Delete: removes the currently selected block on the canvas.
        DeleteSelected,
        /// ⌘D (Windows: Ctrl+D): duplicates the currently selected block on the canvas.
        DuplicateSelected,
        /// Esc: closes block picker, cancels wire drag, or closes the inspector.
        Cancel,
        /// Up arrow inside the block picker modal.
        PickerUp,
        /// Down arrow inside the block picker modal.
        PickerDown,
        /// Enter inside the block picker modal.
        PickerConfirm,
    ]
);

/// Registers the Automations keyboard shortcuts (macOS & Windows via `base/keymap.rs`).
pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-shift-2", Toggle, Some("Workspace")),
            // macOS delivers ⇧⌘2 as cmd-@ on US layouts and cmd-" on Russian layouts.
            KeyBinding::new("cmd-@", Toggle, Some("Workspace")),
            KeyBinding::new("cmd-\"", Toggle, Some("Workspace")),
            KeyBinding::new("cmd-z", Undo, Some("FlowsCanvas")),
            KeyBinding::new("cmd-shift-z", Redo, Some("FlowsCanvas")),
            KeyBinding::new("cmd-y", Redo, Some("FlowsCanvas")),
            KeyBinding::new("backspace", DeleteSelected, Some("FlowsCanvas")),
            KeyBinding::new("delete", DeleteSelected, Some("FlowsCanvas")),
            KeyBinding::new("cmd-d", DuplicateSelected, Some("FlowsCanvas")),
            KeyBinding::new("cmd-backspace", list_menu::DeleteFlow, Some("FlowsCanvas")),
            KeyBinding::new("escape", Cancel, Some("FlowsCanvas")),
            KeyBinding::new("cmd-a", groups::SelectAllNodes, Some("FlowsCanvas")),
            KeyBinding::new("cmd-g", groups::GroupSelection, Some("FlowsCanvas")),
            KeyBinding::new("cmd-shift-g", groups::Ungroup, Some("FlowsCanvas")),
            KeyBinding::new("enter", groups::ConfirmZoneRename, Some("FlowsZoneRename")),
            KeyBinding::new("escape", groups::CancelZoneRename, Some("FlowsZoneRename")),
            KeyBinding::new("escape", Cancel, Some("FlowsPicker")),
            KeyBinding::new("up", PickerUp, Some("FlowsPicker")),
            KeyBinding::new("down", PickerDown, Some("FlowsPicker")),
            KeyBinding::new("enter", PickerConfirm, Some("FlowsPicker")),
        ],
    );
}

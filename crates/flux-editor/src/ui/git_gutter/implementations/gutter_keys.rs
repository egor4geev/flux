//! The keys of the changes' markers.

use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, actions};

use crate::Editor;
use crate::ui::git_gutter::{
    go_to_change, hide_popup, rollback_at_cursors, show_at_cursor, step_popup,
};

actions!(
    git,
    [
        /// ⌥⌘Z: the changes under the cursors go back to HEAD.
        RollbackLines,
        /// ⌃⌥⇧↓ / ⌃⌥⇧↑; in the popup of a change F7 / ⇧F7.
        NextChange,
        PreviousChange,
        /// The popup of the change under the cursor (as a click on its marker).
        ShowChange,
        /// Esc while the popup is shown.
        HideChange,
    ]
);

pub fn init(cx: &mut App) {
    let editor = Some("Editor");
    flux_base::keymap::bind_keys(
        cx,
        [
            // As in JetBrains IDEs (macOS keymap): Rollback, Next / Previous Change.
            KeyBinding::new("alt-cmd-z", RollbackLines, editor),
            KeyBinding::new("ctrl-alt-shift-down", NextChange, editor),
            KeyBinding::new("ctrl-alt-shift-up", PreviousChange, editor),
            KeyBinding::new("escape", HideChange, Some("Editor && showing_change")),
            KeyBinding::new("f7", NextChange, Some("Editor && showing_change")),
            KeyBinding::new("shift-f7", PreviousChange, Some("Editor && showing_change")),
        ],
    );
}

// --- Actions ---

/// The caret goes to the next change; the popup that is open goes with it.
fn step(editor: &mut Editor, forward: bool, cx: &mut Context<Editor>) {
    match editor.git.popup.is_some() {
        true => step_popup(editor, forward, cx),
        false => drop(go_to_change(editor, forward, cx)),
    }
}

/// The editor's git actions.
pub fn actions(root: Div, editor: &Editor, cx: &mut Context<Editor>) -> Div {
    root.on_action(cx.listener(|editor, _: &NextChange, _, cx| step(editor, true, cx)))
        .on_action(cx.listener(|editor, _: &PreviousChange, _, cx| step(editor, false, cx)))
        .on_action(cx.listener(|editor, _: &RollbackLines, _, cx| rollback_at_cursors(editor, cx)))
        .on_action(cx.listener(|editor, _: &ShowChange, _, cx| show_at_cursor(editor, cx)))
        .when(editor.git.popup.is_some(), |root| {
            root.on_action(cx.listener(|editor, _: &HideChange, _, cx| hide_popup(editor, cx)))
        })
}

//! The keys of the dialog, and opening it.

use gpui::{App, Context, KeyBinding, Window, actions};

use crate::editor::ui::go_to_line::GoToLine;
use crate::workspace::Workspace;

actions!(go_to_line, [Toggle, Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("cmd-l", Toggle, Some("Workspace")),
            KeyBinding::new("enter", Confirm, Some("GoToLine")),
            KeyBinding::new("escape", Dismiss, Some("GoToLine")),
        ],
    );
}

pub fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(editor) = workspace.active_editor() else {
        return;
    };
    workspace.toggle_modal(window, cx, move |window, cx| {
        GoToLine::new(editor, window, cx)
    });
}

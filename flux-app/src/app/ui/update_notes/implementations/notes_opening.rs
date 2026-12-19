use flux_update::Manifest;
use gpui::{App, Context, KeyBinding, Window, actions};

use crate::app::ui::update_notes::ReleaseNotes;
use crate::workspace::Workspace;

actions!(release_notes, [Confirm, Dismiss]);

pub fn init(cx: &mut App) {
    let context = Some("ReleaseNotes");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("enter", Confirm, context),
            KeyBinding::new("escape", Dismiss, context),
        ],
    );
}

/// Opens the notes of `manifest` over the window (they stay if already open).
pub fn open(
    workspace: &mut Workspace,
    manifest: Manifest,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if workspace.modal_is::<ReleaseNotes>() {
        return;
    }
    workspace.toggle_dialog(window, cx, |window, cx| {
        ReleaseNotes::new(manifest, window, cx)
    });
}

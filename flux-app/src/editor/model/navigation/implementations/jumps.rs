//! The history of jumps: the current place, going back and forward.

use gpui::App;

use crate::editor::model::navigation::Place;
use crate::workspace::Workspace;

/// How many places Back remembers.
pub(in crate::editor::model::navigation) const HISTORY_LIMIT: usize = 100;

/// The cursor of the active document, if it has a file.
pub(in crate::editor) fn current_place(workspace: &Workspace, cx: &App) -> Option<Place> {
    let editor = workspace.active_editor()?;
    let document = &editor.read(cx).document;
    Some(Place {
        path: document.path()?.to_path_buf(),
        position: document.selection().primary().head,
    })
}

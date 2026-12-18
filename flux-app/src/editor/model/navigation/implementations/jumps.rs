//! The history of jumps: the current place, going back and forward.

use flux_lsp::position;
use gpui::{App, Context, Window};

use crate::editor::locations::NavTarget;
use crate::editor::model::navigation::Place;
use crate::workspace::Workspace;

/// How many places Back remembers.
pub(in crate::editor::model::navigation) const HISTORY_LIMIT: usize = 100;

/// The cursor of the active document, if it has a file.
pub(in crate::editor::model::navigation) fn current_place(
    workspace: &Workspace,
    cx: &App,
) -> Option<Place> {
    let editor = workspace.active_editor()?;
    let document = &editor.read(cx).document;
    Some(Place {
        path: document.path()?.to_path_buf(),
        position: document.selection().primary().head,
    })
}

/// Opens a place from the history, cursor at its position.
pub(in crate::editor::model::navigation) fn go_to_place(
    workspace: &mut Workspace,
    place: Place,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.open_and(place.path, true, window, cx, move |workspace, cx| {
        if let Some(editor) = workspace.active_editor() {
            editor.update(cx, |editor, cx| {
                let position = place.position.min(editor.document.text().len_chars());
                editor.select_range(position..position, cx);
            });
        }
    });
}

/// Jumps to a place the server named (`Back` returns to `origin`): opens the file, cursor at the
/// start of the range, the line in view.
pub(crate) fn jump(
    workspace: &mut Workspace,
    target: NavTarget,
    origin: Option<Place>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if let Some(origin) = origin {
        workspace.navigation.record(origin);
    }
    let range = target.range;
    workspace.open_and(target.path, true, window, cx, move |workspace, cx| {
        if let Some(editor) = workspace.active_editor() {
            editor.update(cx, |editor, cx| {
                let start = position::from_lsp(editor.document.text(), range.start);
                editor.select_range(start..start, cx);
            });
        }
    });
}

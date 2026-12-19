//! Going to a definition and finding usages.

use flux_lsp::position;
use gpui::App;

use crate::editor::locations::NavTarget;
use crate::editor::model::navigation::Request;
use crate::editor::services::navigation::canonical;
use crate::workspace::Workspace;

/// The target is where the cursor already is: the same file, the cursor within its range.
pub(in crate::editor) fn is_at_cursor(
    workspace: &Workspace,
    request: &Request,
    target: &NavTarget,
    cx: &App,
) -> bool {
    let editor = request.editor.read(cx);
    let same_file = editor
        .document
        .path()
        .is_some_and(|path| canonical(path) == canonical(&target.path));
    if !same_file || workspace.active_editor().as_ref() != Some(&request.editor) {
        return false;
    }
    let range = position::range_from_lsp(editor.document.text(), target.range);
    range.contains(&request.cursor) || range.end == request.cursor
}

//! Where a popup starts from: the caret, the middle of the window, the work.

use gpui::{App, Pixels, Point, Window, point, px};

use crate::base::ui::popup::{POPUP_GAP, anchor};
use crate::workspace::Workspace;

/// Under the caret of the focused editor, if it is on screen: where JetBrains puts its quick lists
/// (`showInBestPositionFor`).
pub fn caret_point(workspace: &Workspace, window: &Window, cx: &App) -> Option<Point<Pixels>> {
    let editor = workspace.active_editor()?;
    let editor = editor.read(cx);
    if !editor.focus_handle.is_focused(window) {
        return None;
    }
    let head = editor.document.selection().primary().head;
    let anchor = anchor(editor, head)?;
    Some(point(anchor.x, anchor.line_bottom + px(POPUP_GAP)))
}

/// The middle of the window for a popup `width` wide, a third of the way down: where a menu
/// without a caret reads best.
pub fn window_middle(window: &Window, width: f32) -> Point<Pixels> {
    let size = window.viewport_size();
    point(size.width / 2. - px(width / 2.), size.height / 3.)
}

/// Where a quick list `width` wide opens from the keyboard: under the caret when an editor has
/// focus, otherwise in the middle of the window. (From the mouse, it opens at the element clicked
/// or at the pointer.)
pub fn where_the_work_is(
    workspace: &Workspace,
    width: f32,
    window: &Window,
    cx: &App,
) -> Point<Pixels> {
    caret_point(workspace, window, cx).unwrap_or_else(|| window_middle(window, width))
}

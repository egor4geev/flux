//! Where a popup starts from: the caret, the middle of the window, the work.

use gpui::{App, Corner, Pixels, Point, Window, point, px};

use crate::base::popup::{self, Anchor, POPUP_GAP, Side, window_middle};
use crate::editor::popup::anchor;
use crate::workspace::Workspace;

impl Workspace {
    /// Under the caret of the focused editor, if it is on screen: where JetBrains puts its quick lists
    /// (`showInBestPositionFor`).
    pub(crate) fn caret_point(
        workspace: &Workspace,
        window: &Window,
        cx: &App,
    ) -> Option<Point<Pixels>> {
        let anchor = Self::caret_anchor(workspace, window, cx)?;
        Some(point(anchor.x, anchor.line_bottom + px(POPUP_GAP)))
    }

    /// The caret of the focused editor, if it is on screen.
    pub(super) fn caret_anchor(workspace: &Workspace, window: &Window, cx: &App) -> Option<Anchor> {
        let editor = workspace.active_editor()?;
        let editor = editor.read(cx);
        if !editor.is_focused(window) {
            return None;
        }
        let head = editor.document().selection().primary().head;
        anchor(editor, head)
    }

    /// Moves the open popup to its place in the text: `inset` to the left of it, under its line —
    /// or over it, when a popup `height` high doesn't fit below. The line itself stays in view.
    pub(super) fn anchor_modal_at_text(
        &mut self,
        anchor: Option<Anchor>,
        inset: f32,
        height: f32,
        window: &Window,
    ) {
        let Some(anchor) = anchor else {
            return;
        };
        let x = anchor.x - px(inset);
        let window_height = window.viewport_size().height;
        match popup::side(&anchor, px(height), window_height, Side::Below).0 {
            Side::Below => self.anchor_modal(point(x, anchor.line_bottom + px(POPUP_GAP))),
            Side::Above => self.anchor_modal_at(
                point(x, anchor.line_top - px(POPUP_GAP)),
                Corner::BottomLeft,
            ),
        }
    }

    /// Where a quick list `width` wide opens from the keyboard: under the caret when an editor has
    /// focus, otherwise in the middle of the window. (From the mouse, it opens at the element clicked
    /// or at the pointer.)
    pub(crate) fn where_the_work_is(
        workspace: &Workspace,
        width: f32,
        window: &Window,
        cx: &App,
    ) -> Point<Pixels> {
        Self::caret_point(workspace, window, cx).unwrap_or_else(|| window_middle(window, width))
    }
}

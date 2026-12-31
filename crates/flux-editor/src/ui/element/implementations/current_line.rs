//! The background of the caret's line.

use flux_base::theme::UiColors;
use gpui::{Bounds, PaintQuad, Pixels, Window, fill, point};

use crate::Editor;
use crate::ui::element::LayoutCache;

/// The caret's line, all its rows; a host's, while the keyboard is in it. The line where a program
/// being debugged stands has its own.
pub(in crate::ui::element) fn current_line(
    editor: &Editor,
    layout: &LayoutCache,
    line: usize,
    bounds: Bounds<Pixels>,
    ui: &UiColors,
    window: &Window,
) -> Option<PaintQuad> {
    let selection = editor.document.selection();
    let marked = match editor.is_hosted() {
        true => {
            !editor.behind && !editor.wrap.hides(line) && editor.focus_handle.is_focused(window)
        }
        false => {
            editor.message.is_none() && editor.execution().is_none_or(|mark| mark.line != line)
        }
    };
    (selection.len() == 1 && selection.primary().is_empty() && marked).then(|| {
        let top = layout.line_top(line);
        fill(
            Bounds::from_corners(
                point(bounds.left(), top),
                point(bounds.right(), layout.line_bottom(line)),
            ),
            ui.current_line,
        )
    })
}

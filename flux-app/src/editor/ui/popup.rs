//! Positioning a popup relative to the editor.
use crate::base::{popup::Anchor, theme};
use crate::editor::Editor;
use flux_core::text::line_start;
use gpui::px;
/// Where `pos` is on screen, with the current scroll; `None` if it is not in the visible text.
///
/// The line shapes come from the previous frame, the scroll is the current one: the frame being
/// rendered draws the text with it (unless an autoscroll is pending — then the caller asks for one
/// more frame).
pub fn anchor(editor: &Editor, pos: usize) -> Option<Anchor> {
    let layout = editor.layout.as_ref()?;
    let text = editor.document.text();
    let pos = pos.min(text.len_chars());
    // The row from the previous frame's layout (its x), its place from the current scroll and
    // rows (soft wraps, part 10.5).
    let index = layout.caret_row(text, pos)?;
    let row = &layout.rows[index];
    let x_in_line = row.x_for_column(pos - line_start(text, row.line));
    let bounds = layout.text_bounds;
    let x = bounds.left() + px(theme::TEXT_PADDING - editor.scroll.x) + x_in_line;
    let display_row = editor.wrap.row_of(text, pos);
    let line_top = bounds.top() + layout.line_height * display_row as f32 - px(editor.scroll.y);
    let line_bottom = line_top + layout.line_height;
    let visible = line_bottom > bounds.top()
        && line_top < bounds.bottom()
        && x >= bounds.left()
        && x <= bounds.right();
    visible.then_some(Anchor {
        x,
        line_top,
        line_bottom,
    })
}

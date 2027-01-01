//! The numbers of the lines on screen.

use flux_base::theme::{self, UiColors};
use gpui::{FontWeight, Pixels, Point, ShapedLine, TextRun, Window, font, point, px};

use crate::Editor;
use crate::diagnostics::DiagnosticsPaint;
use crate::ui::element::LayoutCache;
use crate::ui::gutter_marks::column_width;

/// The numbers and where they go: on the first row of each line (its wrapped parts have none, as in
/// JetBrains IDEs). A message field has none.
pub(in crate::ui::element) fn line_numbers(
    editor: &Editor,
    layout: &LayoutCache,
    caret_line: usize,
    diagnostics: &DiagnosticsPaint,
    em: Pixels,
    ui: &UiColors,
    window: &Window,
) -> Vec<(ShapedLine, Point<Pixels>)> {
    if editor.message.is_some() {
        return Vec::new();
    }
    let right = layout.text_bounds.left() - column_width(editor) - em;
    // A host marks the lines of its current block.
    let marked = editor
        .frame_decorations
        .as_ref()
        .and_then(|decorations| decorations.numbers.clone());
    let stands = editor.execution().map(|mark| mark.line);
    let mut numbers = Vec::with_capacity(layout.lines.len());
    for rows in &layout.lines {
        if rows.row < layout.first_row {
            continue;
        }
        let line = rows.line;
        let mark = marked.as_ref().filter(|(lines, _)| lines.contains(&line));
        let color = match (diagnostics.number_color(line), mark) {
            (_, Some((_, color))) => *color,
            (Some(color), None) => color,
            (None, None) if stands == Some(line) => ui.foreground,
            (None, None) if line == caret_line && !editor.is_hosted() => ui.foreground,
            (None, None) => ui.dim,
        };
        let mut font = font(theme::code_font());
        if mark.is_some() || stands == Some(line) {
            font.weight = FontWeight::SEMIBOLD;
        }
        let number = (line + 1).to_string();
        let run = TextRun {
            len: number.len(),
            font,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let size = px(theme::font_size());
        let shaped = window
            .text_system()
            .shape_line(number.into(), size, &[run], None);
        let origin = point(right - shaped.width, layout.row_top(rows.row));
        numbers.push((shaped, origin));
    }
    numbers
}

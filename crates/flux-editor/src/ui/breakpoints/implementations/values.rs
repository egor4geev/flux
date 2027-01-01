//! What the variables of a line hold, after its end: over the background, no part of the text. It
//! takes the room there is and never makes the text wider.

use flux_base::theme::{self, UiColors};
use gpui::{Bounds, TextRun, Window, font, point, px, quad, size};

use crate::Editor;
use crate::element::LayoutCache;
use crate::ui::breakpoints::{ValuePill, scale};

/// From the line's end to the pill.
const GAP: f32 = 16.;

const PADDING: f32 = 7.;

const HEIGHT: f32 = 18.;

const RADIUS: f32 = 4.;

const TEXT: f32 = 11.5;

/// Up to the edge of the text's area.
const EDGE: f32 = 8.;

/// A pill narrower than this says nothing.
const LEAST: f32 = 44.;

pub(in crate::ui::breakpoints) fn value_pills(
    editor: &Editor,
    layout: &LayoutCache,
    ui: UiColors,
    window: &Window,
) -> Vec<ValuePill> {
    let values = &editor.debug.values;
    let scale = scale();
    let mut pills = Vec::new();
    for row in layout.rows.iter().filter(|row| !row.wraps) {
        let Ok(index) = values.binary_search_by_key(&row.line, |value| value.line) else {
            continue;
        };
        let value = &values[index];
        let left = layout.origin.x + row.right() + px(GAP * scale);
        let room = layout.text_bounds.right() - px(EDGE) - left;
        if room < px(LEAST * scale) {
            continue;
        }
        let (color, shade, border) = match value.changed {
            true => (ui.amber, UiColors::tint(ui.amber, 0.08), 0.45),
            false => (ui.text_muted, UiColors::tint(ui.foreground, 0.05), 0.2),
        };
        // The back is the editor's own: over the amber of the line where the program stands, the
        // text wouldn't be read.
        let back = ui.editor.blend(shade);
        let border = UiColors::tint(color, border);
        let font = font(theme::code_font());
        let text_size = px(TEXT * scale);
        let mut runs = vec![TextRun {
            len: value.text.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        }];
        let text_system = window.text_system();
        let inside = room - px(PADDING * 2. * scale);
        let text = text_system.line_wrapper(font, text_size).truncate_line(
            value.text.clone(),
            inside,
            "…",
            &mut runs,
        );
        let text = text_system.shape_line(text, text_size, &runs, None);
        let height = px(HEIGHT * scale).min(layout.line_height - px(2.));
        let top = layout.row_top(row.row) + (layout.line_height - height) / 2.;
        let width = text.width + px(PADDING * 2. * scale);
        pills.push(ValuePill {
            pill: quad(
                Bounds::new(point(left, top), size(width, height)),
                px(RADIUS * scale),
                back,
                px(1.),
                border,
                Default::default(),
            ),
            origin: point(left + px(PADDING * scale), top),
            text,
            height,
        });
    }
    pills
}

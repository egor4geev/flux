//! Painting the decorations the viewer draws in an editor.

use flux_core::Rope;
use gpui::{Bounds, Pixels, fill, point, px};

use crate::base::theme::UiColors;
use crate::editor::element::LayoutCache;
use crate::editor::ui::diff::{Decorations, DecorationsPaint};

/// Quads for the decorations that touch the visible lines.
pub fn prepaint_decorations(
    decorations: Option<&Decorations>,
    text: &Rope,
    layout: &LayoutCache,
    last_line: usize,
    bounds: Bounds<Pixels>,
    _ui: &UiColors,
) -> DecorationsPaint {
    let mut paint = DecorationsPaint::default();
    let Some(decorations) = decorations else {
        return paint;
    };
    let first_line = layout.first_line;
    for (lines, color) in &decorations.lines {
        let start = lines.start.max(first_line);
        let end = lines.end.min(last_line);
        if start >= end {
            continue;
        }
        paint.lines.push(fill(
            Bounds::from_corners(
                point(bounds.left(), layout.line_top(start)),
                point(bounds.right(), layout.line_top(end)),
            ),
            *color,
        ));
    }
    for (line, color) in &decorations.boundaries {
        if *line < first_line || *line > last_line {
            continue;
        }
        let y = layout.line_top(*line);
        paint.lines.push(fill(
            Bounds::from_corners(
                point(bounds.left(), y - px(1.)),
                point(bounds.right(), y + px(1.)),
            ),
            *color,
        ));
    }
    for (range, color) in &decorations.words {
        for segment in layout.segments(text, range.start, range.end, px(0.)) {
            paint.words.push(fill(
                Bounds::from_corners(
                    point(segment.left, segment.top),
                    point(segment.right, segment.top + layout.line_height),
                ),
                *color,
            ));
        }
    }
    paint
}

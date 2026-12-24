//! Painting what a host draws in an editor: the colors of its blocks, the empty rows it adds.

use std::ops::Range;

use flux_core::Rope;
use gpui::{Bounds, PaintQuad, Pixels, fill, point, px};

use crate::element::LayoutCache;
use crate::ui::diff::{Decorations, DecorationsPaint};
use crate::wrap::WrapMap;
use flux_base::theme::{self, UiColors};

/// The corners of a changed word's background.
const WORD_RADIUS: f32 = 3.;

/// Its height, in font sizes: words changed in lines one under another don't grow together.
const WORD_HEIGHT: f32 = 1.3;

/// Quads for the decorations and the empty rows that touch the visible lines.
pub fn prepaint_decorations(
    decorations: Option<&Decorations>,
    text: &Rope,
    layout: &LayoutCache,
    wrap: &WrapMap,
    last_line: usize,
    bounds: Bounds<Pixels>,
    ui: &UiColors,
) -> DecorationsPaint {
    let mut paint = DecorationsPaint {
        lines: empty_rows(layout, wrap, bounds),
        ..DecorationsPaint::default()
    };
    let Some(decorations) = decorations else {
        return paint;
    };
    let first_line = layout.first_line;
    let area = |lines: &Range<usize>| {
        let start = lines.start.max(first_line);
        let end = lines.end.min(last_line);
        (start < end).then(|| {
            Bounds::from_corners(
                point(bounds.left(), layout.line_top(start)),
                point(bounds.right(), layout.bottom_before(end)),
            )
        })
    };
    for (lines, color) in &decorations.lines {
        let quad = area(lines).map(|area| fill(area, *color));
        paint.lines.extend(quad);
    }
    let veil = UiColors::tint(ui.editor, 0.5);
    for lines in &decorations.quiet {
        paint.veils.extend(area(lines).map(|area| fill(area, veil)));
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
    let height = px(theme::font_size() * WORD_HEIGHT).min(layout.line_height);
    let inset = (layout.line_height - height) / 2.;
    for (range, color) in &decorations.words {
        for segment in layout.segments(text, range.start, range.end, px(0.)) {
            let word = Bounds::from_corners(
                point(segment.left, segment.top + inset),
                point(segment.right, segment.top + inset + height),
            );
            let quad = fill(word, *color).corner_radii(px(WORD_RADIUS));
            paint.words.push(quad);
        }
    }
    paint
}

/// The empty rows a host adds that have a fill.
fn empty_rows(layout: &LayoutCache, wrap: &WrapMap, bounds: Bounds<Pixels>) -> Vec<PaintQuad> {
    let rows = (bounds.size.height / layout.line_height).ceil() as usize + 1;
    wrap.gaps()
        .in_rows(layout.first_row..layout.first_row + rows)
        .filter_map(|(gap, row)| {
            let area = Bounds::from_corners(
                point(bounds.left(), layout.row_top(row)),
                point(bounds.right(), layout.row_top(row + gap.rows)),
            );
            Some(fill(area, gap.fill?))
        })
        .collect()
}

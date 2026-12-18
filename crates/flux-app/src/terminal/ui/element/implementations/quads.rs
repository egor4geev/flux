//! Rectangles: cell backgrounds, the selection, search matches, the scroll thumb.

use flux_term::{Content, GridPoint, Rgb};
use gpui::{Bounds, Hsla, PaintQuad, Pixels, fill, point, px, size};

use crate::base::theme::UiColors;
use crate::terminal::model::palette::color;
use crate::terminal::ui::element::TerminalLayout;

/// Cell backgrounds, merged into one rectangle per stretch of adjacent cells of the same color.
pub(in crate::terminal::ui::element) fn cell_backgrounds(
    content: &Content,
    layout: &TerminalLayout,
    quads: &mut Vec<PaintQuad>,
) {
    // (row, first column, columns, color)
    let mut span: Option<(usize, usize, usize, Rgb)> = None;
    let flush = |span: Option<(usize, usize, usize, Rgb)>, quads: &mut Vec<PaintQuad>| {
        if let Some((row, column, width, bg)) = span {
            quads.push(fill(layout.cell_bounds(row, column, width), color(bg)));
        }
    };
    for cell in &content.cells {
        let Some(bg) = cell.bg else {
            continue;
        };
        let width = if cell.flags.wide { 2 } else { 1 };
        match &mut span {
            Some((row, column, columns, color))
                if *row == cell.row && *column + *columns == cell.column && *color == bg =>
            {
                *columns += width;
            }
            _ => {
                flush(span.take(), quads);
                span = Some((cell.row, cell.column, width, bg));
            }
        }
    }
    flush(span, quads);
}

/// The columns of viewport row `row` covered by a range from `start` to `end` (grid points,
/// inclusive) that runs through whole lines in between.
pub(in crate::terminal::ui::element) fn row_span(
    content: &Content,
    row: usize,
    start: GridPoint,
    end: GridPoint,
) -> Option<(usize, usize)> {
    let line = content.grid_line(row);
    if line < start.line || line > end.line {
        return None;
    }
    let last_column = content.columns.saturating_sub(1);
    let from = if line == start.line { start.column } else { 0 };
    let to = if line == end.line {
        end.column.min(last_column)
    } else {
        last_column
    };
    (from <= to).then_some((from, to))
}

/// The selected cells of each visible row, as one rectangle per row.
pub(in crate::terminal::ui::element) fn selection_quads(
    content: &Content,
    layout: &TerminalLayout,
    color: Hsla,
    quads: &mut Vec<PaintQuad>,
) {
    let Some(selection) = content.selection else {
        return;
    };
    for row in 0..content.rows {
        let span = if selection.block {
            let line = content.grid_line(row);
            (selection.start.line..=selection.end.line)
                .contains(&line)
                .then(|| {
                    (
                        selection.start.column.min(selection.end.column),
                        selection.start.column.max(selection.end.column),
                    )
                })
        } else {
            row_span(content, row, selection.start, selection.end)
        };
        if let Some((from, to)) = span {
            quads.push(fill(layout.cell_bounds(row, from, to - from + 1), color));
        }
    }
}

/// Search matches on the visible rows; the current one brighter and over the others.
pub(in crate::terminal::ui::element) fn match_quads(
    content: &Content,
    layout: &TerminalLayout,
    matches: &[flux_term::SearchMatch],
    active: Option<usize>,
    (color, active_color): (Hsla, Hsla),
    quads: &mut Vec<PaintQuad>,
) {
    if matches.is_empty() {
        return;
    }
    let top = content.grid_line(0);
    let bottom = content.grid_line(content.rows.saturating_sub(1));
    // Matches are in order: skip those that end above the screen, stop below it.
    let first = matches.partition_point(|m| m.end.line < top);
    let push = |m: &flux_term::SearchMatch, color: Hsla, quads: &mut Vec<PaintQuad>| {
        for line in m.start.line.max(top)..=m.end.line.min(bottom) {
            let Some(row) = content.viewport_row(line) else {
                continue;
            };
            if let Some((from, to)) = row_span(content, row, m.start, m.end) {
                quads.push(fill(layout.cell_bounds(row, from, to - from + 1), color));
            }
        }
    };
    for (index, m) in matches.iter().enumerate().skip(first) {
        if m.start.line > bottom {
            break;
        }
        if Some(index) != active {
            push(m, color, quads);
        }
    }
    if let Some(m) = active.and_then(|index| matches.get(index)) {
        push(m, active_color, quads);
    }
}

/// While the view is scrolled back: a thin thumb at the right edge that shows where the screen is
/// in the scrollback. It sits in the padding to the right of the grid.
pub(in crate::terminal::ui::element) fn scroll_thumb(
    content: &Content,
    bounds: Bounds<Pixels>,
    color: Hsla,
) -> Option<PaintQuad> {
    if content.display_offset == 0 || content.history_size == 0 {
        return None;
    }
    const WIDTH: f32 = 3.;
    const MIN_HEIGHT: f32 = 24.;
    let height = f32::from(bounds.size.height);
    let total = (content.history_size + content.rows) as f32;
    let thumb = (height * content.rows as f32 / total)
        .max(MIN_HEIGHT)
        .min(height);
    let scrolled = (content.history_size - content.display_offset.min(content.history_size)) as f32;
    let top = (height - thumb) * scrolled / content.history_size as f32;
    let quad = fill(
        Bounds::new(
            point(bounds.right() + px(2.), bounds.top() + px(top)),
            size(px(WIDTH), px(thumb)),
        ),
        UiColors::tint(color, 0.3),
    );
    Some(quad.corner_radii(px(WIDTH / 2.)))
}

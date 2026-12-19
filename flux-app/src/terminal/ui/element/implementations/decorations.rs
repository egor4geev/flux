//! Lines over the text: underlines and strike-throughs of the cells, the link under the
//! mouse.

use flux_term::{Content, GridPoint, RenderCell, Rgb, Underline};
use gpui::{Hsla, Pixels, StrikethroughStyle, UnderlineStyle, Window, point, px};

use crate::terminal::model::palette::color;
use crate::terminal::ui::element::{Decoration, DecorationKind, Metrics, TerminalLayout, row_span};

pub(in crate::terminal::ui::element) fn paint_decoration(
    decoration: &Decoration,
    window: &mut Window,
) {
    match decoration.kind {
        DecorationKind::Line | DecorationKind::Wavy => window.paint_underline(
            decoration.origin,
            decoration.width,
            &UnderlineStyle {
                thickness: px(1.),
                color: Some(decoration.color),
                wavy: decoration.kind == DecorationKind::Wavy,
            },
        ),
        DecorationKind::Strike => window.paint_strikethrough(
            decoration.origin,
            decoration.width,
            &StrikethroughStyle {
                thickness: px(1.),
                color: Some(decoration.color),
            },
        ),
    }
}

/// Underlines and strike-throughs of the cells, one line per stretch of adjacent cells with the
/// same style and color (blank cells included: an underlined gap stays underlined).
pub(in crate::terminal::ui::element) fn text_decorations(
    content: &Content,
    layout: &TerminalLayout,
    metrics: &Metrics,
) -> Vec<Decoration> {
    // (row, first column, columns, color, style)
    type Span = (usize, usize, usize, Rgb, Underline);
    let mut underlines: Vec<Span> = Vec::new();
    let mut strikes: Vec<Span> = Vec::new();
    let extend = |spans: &mut Vec<Span>, cell: &RenderCell, style: Underline| {
        let width = if cell.flags.wide { 2 } else { 1 };
        match spans.last_mut() {
            Some((row, column, columns, fg, kind))
                if *row == cell.row
                    && *column + *columns == cell.column
                    && *fg == cell.fg
                    && *kind == style =>
            {
                *columns += width
            }
            _ => spans.push((cell.row, cell.column, width, cell.fg, style)),
        }
    };
    for cell in &content.cells {
        if cell.flags.underline != Underline::None {
            extend(&mut underlines, cell, cell.flags.underline);
        }
        if cell.flags.strikeout {
            extend(&mut strikes, cell, Underline::Single);
        }
    }

    let mut decorations = Vec::new();
    for (row, column, columns, fg, style) in underlines {
        let cell = layout.cell_bounds(row, column, columns);
        let y = cell.top() + metrics.underline;
        let line = |y: Pixels, kind: DecorationKind| Decoration {
            origin: point(cell.left(), y),
            width: cell.size.width,
            color: color(fg),
            kind,
        };
        match style {
            Underline::None => {}
            Underline::Single => decorations.push(line(y, DecorationKind::Line)),
            Underline::Curly => decorations.push(line(y - px(1.), DecorationKind::Wavy)),
            Underline::Double => {
                decorations.push(line(y - px(1.), DecorationKind::Line));
                decorations.push(line(y + px(1.), DecorationKind::Line));
            }
            // Short segments along the cells: two per cell for dots, one for dashes.
            Underline::Dotted | Underline::Dashed => {
                let pieces_per_cell = if style == Underline::Dotted { 4 } else { 2 };
                let piece = metrics.cell_width / pieces_per_cell as f32;
                for i in (0..columns * pieces_per_cell).step_by(2) {
                    decorations.push(Decoration {
                        origin: point(cell.left() + piece * i as f32, y),
                        width: piece,
                        color: color(fg),
                        kind: DecorationKind::Line,
                    });
                }
            }
        }
    }
    for (row, column, columns, fg, _) in strikes {
        let cell = layout.cell_bounds(row, column, columns);
        decorations.push(Decoration {
            origin: point(cell.left(), cell.top() + metrics.strike),
            width: cell.size.width,
            color: color(fg),
            kind: DecorationKind::Strike,
        });
    }
    decorations
}

/// The link under the mouse (⌘ held): underlined along its cells, row by row.
pub(in crate::terminal::ui::element) fn link_underline(
    content: &Content,
    layout: &TerminalLayout,
    metrics: &Metrics,
    start: GridPoint,
    end: GridPoint,
    color: Hsla,
    decorations: &mut Vec<Decoration>,
) {
    for row in 0..content.rows {
        if let Some((from, to)) = row_span(content, row, start, end) {
            let cell = layout.cell_bounds(row, from, to - from + 1);
            decorations.push(Decoration {
                origin: point(cell.left(), cell.top() + metrics.underline),
                width: cell.size.width,
                color,
                kind: DecorationKind::Line,
            });
        }
    }
}

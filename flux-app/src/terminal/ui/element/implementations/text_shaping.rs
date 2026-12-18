//! The text: fonts, shaping, runs of adjacent cells placed at their first cell, and the cell
//! under the cursor.

use std::cell::RefCell;
use std::collections::HashMap;

use flux_term::{Content, RenderCell, Rgb};
use gpui::{
    Font, FontStyle, FontWeight, Hsla, Pixels, Point, ShapedLine, SharedString, TextRun, Window, px,
};

use crate::terminal::model::palette::color;
use crate::terminal::ui::element::{Metrics, TerminalLayout};

pub(in crate::terminal::ui::element) fn run(font: &Font, len: usize) -> TextRun {
    TextRun {
        len,
        font: font.clone(),
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

pub(in crate::terminal::ui::element) fn styled_font(base: &Font, bold: bool, italic: bool) -> Font {
    Font {
        weight: if bold {
            FontWeight::BOLD
        } else {
            FontWeight::NORMAL
        },
        style: if italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
        ..base.clone()
    }
}

pub(in crate::terminal::ui::element) fn shape(
    window: &mut Window,
    text: impl Into<SharedString>,
    font: &Font,
    color: Hsla,
    metrics: &Metrics,
) -> ShapedLine {
    let text = text.into();
    let style = TextRun {
        color,
        ..run(font, text.len())
    };
    window
        .text_system()
        .shape_line(text, metrics.font_size, &[style], None)
}

/// The cell at a viewport position, if it has anything to draw (cells come row by row, left to
/// right).
pub(in crate::terminal::ui::element) fn cell_at(
    content: &Content,
    row: usize,
    column: usize,
) -> Option<&RenderCell> {
    content
        .cells
        .binary_search_by(|cell| (cell.row, cell.column).cmp(&(row, column)))
        .ok()
        .map(|index| &content.cells[index])
}

thread_local! {
    /// Whether a non-ASCII character takes exactly one cell in the code font; measured once.
    static FITS_CELL: RefCell<HashMap<char, bool>> = RefCell::new(HashMap::new());
}

/// Whether `c` takes exactly one cell in the code font, so it can share a run with its neighbors
/// without shifting them. ASCII always does; anything else is measured once: a character the font
/// lacks comes from a fallback font (a Nerd Font icon, a symbol) with an advance of its own.
fn fits_cell(c: char, metrics: &Metrics, window: &Window) -> bool {
    if c.is_ascii() {
        return true;
    }
    FITS_CELL.with(|cache| {
        *cache.borrow_mut().entry(c).or_insert_with(|| {
            let text_system = window.text_system();
            let font_id = text_system.resolve_font(&metrics.font);
            text_system
                .advance(font_id, metrics.font_size, c)
                .is_ok_and(|advance| (advance.width - metrics.cell_width).abs() < px(0.25))
        })
    })
}

/// Runs of adjacent cells with the same style, each shaped on its own and placed at its first
/// cell. Blank cells are skipped; a wide character or one that doesn't fit a cell exactly gets a
/// run of its own. `skip` is the cell under a solid block cursor, drawn separately.
pub(in crate::terminal::ui::element) fn text_runs(
    content: &Content,
    layout: &TerminalLayout,
    metrics: &Metrics,
    skip: Option<(usize, usize)>,
    window: &mut Window,
) -> Vec<(Point<Pixels>, ShapedLine)> {
    struct Run {
        row: usize,
        column: usize,
        /// The column a cell must be at to join; `None` — the run takes no more cells.
        next_column: Option<usize>,
        text: String,
        fg: Rgb,
        bold: bool,
        italic: bool,
    }
    let mut runs: Vec<Run> = Vec::new();
    for cell in &content.cells {
        if (cell.c == ' ' && cell.zerowidth.is_none()) || skip == Some((cell.row, cell.column)) {
            continue;
        }
        let alone = cell.flags.wide || !fits_cell(cell.c, metrics, window);
        let joins = !alone
            && runs.last().is_some_and(|run| {
                run.row == cell.row
                    && run.next_column == Some(cell.column)
                    && run.fg == cell.fg
                    && run.bold == cell.flags.bold
                    && run.italic == cell.flags.italic
            });
        if !joins {
            runs.push(Run {
                row: cell.row,
                column: cell.column,
                next_column: None,
                text: String::new(),
                fg: cell.fg,
                bold: cell.flags.bold,
                italic: cell.flags.italic,
            });
        }
        let run = runs.last_mut().expect("a run was just pushed");
        run.text.push(cell.c);
        run.text.extend(cell.zerowidth.iter().flatten());
        run.next_column = (!alone).then_some(cell.column + 1);
    }

    runs.into_iter()
        .map(|run| {
            let font = styled_font(&metrics.font, run.bold, run.italic);
            let line = shape(window, run.text, &font, color(run.fg), metrics);
            (layout.cell_bounds(run.row, run.column, 1).origin, line)
        })
        .collect()
}

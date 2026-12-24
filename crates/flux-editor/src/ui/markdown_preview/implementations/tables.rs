//! Drawing tables: as wide as their text, lines around every cell.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, SharedString, Window, div, px};

use crate::model::markdown_preview::{column_widths, with_pills};
use crate::ui::markdown_preview::{Ctx, Place, TEXT_LINE, TEXT_SIZE, doc_text, element_id};
use flux_base::markdown::{self, Align, Span, Table};
use flux_base::theme::UiColors;

const CELL_PADDING_X: f32 = 12.;
const CELL_PADDING_Y: f32 = 6.;

/// A word longer than this (an address, a path) breaks rather than widening its column.
const WORD_MAX: f32 = 180.;

/// A table: a header on a tinted background, as narrow as its text allows; one wider than its room
/// scrolls sideways.
pub(in crate::ui::markdown_preview) fn render_table(
    table: &Table,
    place: Place,
    ctx: &Rc<Ctx>,
    ui: UiColors,
    window: &mut Window,
) -> AnyElement {
    let columns = table.align.len().max(1);
    let widths = {
        let mut measured = ctx.tables.borrow_mut();
        let asked = measured
            .entry((place.item, place.id))
            .or_insert_with(|| measure(table, columns, ui, window));
        // A pixel is the line at the table's left.
        column_widths(asked, place.room - 1.)
    };
    let header_empty = table
        .header
        .iter()
        .all(|cell| cell.iter().all(|span| span.text.trim().is_empty()));
    let row = |index: usize, cells: &[Vec<Span>], weight: FontWeight| {
        div().flex().children((0..columns).map(|column| {
            let spans = cells.get(column).map_or(&[][..], Vec::as_slice);
            let id = place.id + (1 + index * columns + column) as u64;
            div()
                .flex_none()
                .w(px(widths[column]))
                .min_h(px(TEXT_LINE + 2. * CELL_PADDING_Y + 1.))
                .px(px(CELL_PADDING_X))
                .py(px(CELL_PADDING_Y))
                .border_r_1()
                .border_b_1()
                .border_color(ui.divider)
                .map(
                    |cell| match table.align.get(column).copied().unwrap_or_default() {
                        Align::Left => cell.text_left(),
                        Align::Center => cell.text_center(),
                        Align::Right => cell.text_right(),
                    },
                )
                .child(doc_text(
                    element_id(id),
                    spans,
                    place.color,
                    weight,
                    ctx,
                    ui,
                ))
        }))
    };
    let body = div()
        .flex_none()
        .flex()
        .flex_col()
        .border_t_1()
        .border_l_1()
        .border_color(ui.divider)
        // A header of empty cells (`| | |`, a table of two columns without titles) isn't drawn.
        .when(!header_empty, |body| {
            body.child(row(0, &table.header, FontWeight::SEMIBOLD).bg(ui.hover))
        })
        .children(
            table
                .rows
                .iter()
                .enumerate()
                .map(|(index, cells)| row(index + 1, cells, FontWeight::NORMAL)),
        );
    // The cells take the block's ids from 1 on: the frame's is far past them, in the block's range.
    let mut frame = div()
        .id(element_id(place.id + (1 << 19)))
        .max_w_full()
        .flex()
        .overflow_x_scroll();
    // The wheel stays the page's.
    frame.style().restrict_scroll_to_axis = Some(true);
    frame.child(body).into_any_element()
}

/// What each column asks for: the width of its longest word and of its longest cell.
fn measure(table: &Table, columns: usize, ui: UiColors, window: &Window) -> Vec<(f32, f32)> {
    let mut asked = vec![(0f32, 0f32); columns];
    let header = (&table.header, FontWeight::SEMIBOLD);
    let rows = table.rows.iter().map(|row| (row, FontWeight::NORMAL));
    for (cells, weight) in std::iter::once(header).chain(rows) {
        for (column, spans) in cells.iter().enumerate().take(columns) {
            let (word, cell) = text_widths(spans, weight, ui, window);
            asked[column].0 = asked[column].0.max(word);
            asked[column].1 = asked[column].1.max(cell);
        }
    }
    let inset = 2. * CELL_PADDING_X + 1.;
    asked
        .into_iter()
        .map(|(word, cell)| (word.ceil() + inset, cell.ceil() + inset))
        .collect()
}

/// The width of a text's longest word (within [`WORD_MAX`]) and of the text on one line. A word takes
/// the space after it along: without room for it, the space would start the next row.
fn text_widths(spans: &[Span], weight: FontWeight, ui: UiColors, window: &Window) -> (f32, f32) {
    let (spans, _) = with_pills(spans);
    let (text, runs) = markdown::styled_parts(&spans, ui.foreground, ui, weight, false, None);
    let Ok(lines) =
        window
            .text_system()
            .shape_text(SharedString::from(text), px(TEXT_SIZE), &runs, None, None)
    else {
        return (0., 0.);
    };
    let (mut word_width, mut width) = (0f32, 0f32);
    for line in &lines {
        width = width.max(f32::from(line.width()));
        let mut start = 0;
        for word in line.text.split(' ') {
            let next = (start + word.len() + 1).min(line.text.len());
            let x = |index| f32::from(line.unwrapped_layout.x_for_index(index));
            word_width = word_width.max((x(next) - x(start)).min(WORD_MAX));
            start = next;
        }
    }
    (word_width, width)
}

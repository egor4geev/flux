//! Drawing tables: the frame and the widths of the columns.

use gpui::prelude::*;
use gpui::{AnyElement, Div, ElementId, FontWeight, Hsla, div, px};

use crate::base::api::{Align, Table};
use crate::base::components::RADIUS_SM;
use crate::base::model::markdown::Span;
use crate::base::selection::{Collect, Joint};
use crate::base::theme::UiColors;
use crate::base::ui::markdown::{ColumnFit, Marks, TextIds, clickable, styled_parts};

/// A word longer than this (a link, a path) breaks rather than widening its column.
pub(in crate::base::ui::markdown) const TABLE_WORD_CAP: usize = 24;

/// About how wide a character of the chat's text is (13.5 px): a column's least width is guessed
/// from its longest word with it.
const TABLE_CHAR_WIDTH: f32 = 8.;

/// `table` as wide as its room, but no narrower than its columns' longest words: in a narrow chat it
/// scrolls sideways — only sideways, the vertical wheel stays the chat's — rather than breaking them,
/// as tables do on GitHub.
pub(crate) fn table_frame(
    id: ElementId,
    fits: &[ColumnFit],
    char_width: f32,
    inset: f32,
    table: Div,
) -> AnyElement {
    // The columns and the table's own line on both sides.
    let least = fits
        .iter()
        .map(|fit| fit.least(char_width, inset))
        .sum::<f32>()
        + 2.;
    let mut frame = div().id(id).w_full().overflow_x_scroll();
    frame.style().restrict_scroll_to_axis = Some(true);
    frame.child(table.min_w(px(least))).into_any_element()
}

/// How each column of `table` takes the table's width ([`ColumnFit`]).
pub(crate) fn column_fits(table: &Table) -> Vec<ColumnFit> {
    (0..table.align.len().max(1))
        .map(|column| {
            let mut fit = ColumnFit::default();
            for spans in std::iter::once(&table.header)
                .chain(&table.rows)
                .filter_map(|row| row.get(column))
            {
                let mut cell = 0;
                for span in spans {
                    // Code is wider: its font, and the padding of its background.
                    let slack = if span.style.code { 2 } else { 0 };
                    cell += span.text.chars().count() + slack;
                    for word in span.text.split_whitespace() {
                        let word = word.chars().count() + slack;
                        fit.word = fit.word.max(word.min(TABLE_WORD_CAP));
                    }
                }
                fit.cell = fit.cell.max(cell);
            }
            fit
        })
        .collect()
}

/// A table: a header row on a tinted background, rows between thin lines, columns as wide as their
/// text asks ([`ColumnFit`]), the cells' text wrapping.
#[allow(clippy::too_many_arguments)]
pub(in crate::base::ui::markdown) fn render_table(
    table: &Table,
    color: Hsla,
    ui: UiColors,
    chat: bool,
    marks: Option<&Marks>,
    texts: &TextIds,
    block: usize,
    select: Option<&Collect>,
) -> AnyElement {
    let columns = table.align.len().max(1);
    let fits = column_fits(table);
    let row = |row_index: usize, cells: &[Vec<Span>], header: bool| {
        div()
            .flex()
            .when(header, |row| row.bg(UiColors::tint(ui.foreground, 0.05)))
            .children(cells.iter().enumerate().map(|(column, spans)| {
                let align = table.align.get(column).copied().unwrap_or_default();
                // A block, not a flex row: the text takes the cell's width and wraps in it (gpui
                // measures a text's least width as the whole of it, so a flex item of text never
                // wrapped and ran into the next column).
                let fit = fits.get(column).copied().unwrap_or_default();
                fit.sized(div(), TABLE_CHAR_WIDTH, 17.)
                    .px_2()
                    .py_1()
                    .when(column > 0, |cell| {
                        cell.border_l_1().border_color(ui.divider)
                    })
                    .map(|cell| match align {
                        Align::Left => cell.text_left(),
                        Align::Center => cell.text_center(),
                        Align::Right => cell.text_right(),
                    })
                    .child({
                        let weight = if header {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        };
                        let (text, runs) = styled_parts(spans, color, ui, weight, chat, marks);
                        let id = texts.id(block, 1 + row_index * columns + column);
                        // In a copy: rows on their lines, cells apart by tabs.
                        let joint = match (row_index, column) {
                            (0, 0) => Joint::Block,
                            (_, 0) => Joint::Line,
                            _ => Joint::Cell,
                        };
                        let select = select.map(|select| (select, joint, None));
                        clickable(id, text, runs, spans, ui, select)
                    })
            }))
    };
    let body = div()
        .flex()
        .flex_col()
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(ui.divider)
        .overflow_hidden()
        .child(row(0, &table.header, true))
        .children(table.rows.iter().enumerate().map(|(index, cells)| {
            row(index + 1, cells, false)
                .border_t_1()
                .border_color(ui.divider)
        }));
    // The cells' texts are 1 and on: 0 is the frame's.
    table_frame(texts.id(block, 0), &fits, TABLE_CHAR_WIDTH, 17., body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::markdown::{Block, parse};

    #[test]
    fn table_columns_fit_their_words_and_cells() {
        let blocks = parse(
            "| Задача | Спринт | Ссылка |\n|---|---|---|\n| DE-2479 — Выгрузка звонков из UIS | `2026_24` | https://tracker.example.com/issues/DE-2479 |",
        );
        let Block::Table(table) = &blocks[0] else {
            panic!("{blocks:#?}");
        };
        let fits = column_fits(table);
        // Sentences: the column starts at its longest word, grows by its longest cell.
        assert_eq!(fits[0], ColumnFit { word: 8, cell: 33 });
        // A column of codes stays as narrow as its code, which is wider than its letters.
        assert_eq!(fits[1], ColumnFit { word: 9, cell: 9 });
        // A link breaks rather than widening its column past the cap.
        assert_eq!(fits[2].word, TABLE_WORD_CAP);
    }
}

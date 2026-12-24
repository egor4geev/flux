//! The lines of the card: a file's header, a place.

use std::ops::Range;

use flux_base::display::{display_line, text_runs};
use flux_base::icons::file_icon;
use flux_base::theme::{self, Theme, UiColors};
use flux_core::Rope;
use gpui::prelude::*;
use gpui::{Div, FontWeight, Hsla, Stateful, StyledText, TextRun, div, font, px};

use crate::locations::LocationRow;
use crate::ui::popup::{self, ROW_HEIGHT, ROW_PADDING};

/// How strongly the symbol is marked in its line.
const MARK_ALPHA: f32 = 0.28;

/// The file the places under it are in: its icon, name and folder.
pub(in crate::ui::usages) fn file_row(row: &LocationRow, ui: UiColors) -> Div {
    div()
        .w_full()
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING))
        .flex()
        .items_center()
        .gap(px(7.))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .child(file_icon(&row.file_name, &ui).render())
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::SEMIBOLD)
                .child(row.file_name.clone()),
        )
        .child(div().min_w_0().truncate().child(row.folder.clone()))
}

/// A place: the number of its line and the line, the symbol marked.
pub(in crate::ui::usages) fn place_row(
    index: usize,
    row: &LocationRow,
    selected: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let ui = theme.ui;
    popup::row(index, selected, ui)
        .font_family(theme::code_font())
        .text_size(px(12.5))
        .child(
            div()
                .flex_none()
                .min_w(px(30.))
                .text_right()
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(row.line.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .child(code(row, theme)),
        )
}

/// The line with its syntax colors and the symbol on a tint.
fn code(row: &LocationRow, theme: &Theme) -> StyledText {
    let (text, char_to_byte) = display_line(&Rope::from_str(&row.text), 0);
    let base = TextRun {
        len: 0,
        font: font(theme::code_font()),
        color: theme.ui.foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let runs = text_runs(&row.highlights, &char_to_byte, &base, |scope| {
        theme.syntax_style(scope)
    });
    let last = char_to_byte.len().saturating_sub(1);
    let byte = |column: usize| char_to_byte.get(column.min(last)).copied().unwrap_or(0);
    let symbol = byte(row.symbol.start)..byte(row.symbol.end);
    let mark = UiColors::tint(theme.ui.warning, MARK_ALPHA);
    StyledText::new(text).with_runs(marked(runs, symbol, mark))
}

/// The runs with these bytes of the text on `color`.
fn marked(runs: Vec<TextRun>, range: Range<usize>, color: Hsla) -> Vec<TextRun> {
    let mut out = Vec::with_capacity(runs.len() + 2);
    let mut start = 0;
    for run in runs {
        let end = start + run.len;
        let from = range.start.clamp(start, end);
        let to = range.end.clamp(from, end);
        let pieces = [
            (from - start, None),
            (to - from, Some(color)),
            (end - to, None),
        ];
        for (len, background_color) in pieces {
            if len > 0 {
                out.push(TextRun {
                    len,
                    background_color,
                    ..run.clone()
                });
            }
        }
        start = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_symbol_is_marked_across_the_runs() {
        let color = Hsla::default();
        let run = |len| TextRun {
            len,
            font: font("x"),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shape = |range| {
            marked(vec![run(4), run(6)], range, color)
                .iter()
                .map(|run| (run.len, run.background_color.is_some()))
                .collect::<Vec<_>>()
        };
        assert_eq!(shape(2..7), [(2, false), (2, true), (3, true), (3, false)]);
        assert_eq!(shape(0..4), [(4, true), (6, false)]);
        assert_eq!(shape(5..5), [(4, false), (1, false), (5, false)]);
    }
}

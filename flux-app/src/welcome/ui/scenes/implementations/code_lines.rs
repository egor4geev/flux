use gpui::prelude::*;
use gpui::{App, Div, FontWeight, div, px};

use crate::base::theme::{self, Theme};
use crate::welcome::ui::scenes::{SCENE_CODE, SCENE_LINE_HEIGHT};

/// The width of the line numbers' column in [`code_lines`].
pub const GUTTER_WIDTH: f32 = 34.;

/// The code font's advance at [`SCENE_CODE`]: the monospaced fonts Flux uses are 0.6 em wide.
pub const CODE_ADVANCE: f32 = SCENE_CODE * 0.6;

/// The padding above the first line of [`code_lines`].
const CODE_TOP: f32 = 6.;

/// A line of code: pieces with their highlight scope (`None` — plain text), colored by the theme.
pub type CodeLine<'a> = &'a [(Option<&'a str>, &'a str)];

/// Lines of code with their numbers from `first`, in the code font and the theme's colors;
/// `current` — the caret's line, with the current line's background.
pub fn code_lines(lines: &[CodeLine], first: usize, current: Option<usize>, cx: &App) -> Div {
    code_lines_marked(lines, first, current, None, cx)
}

/// [`code_lines`] with a problem underlined with a wavy line in the error color: `(line, column,
/// length)` in characters (within one piece of the line).
pub(in crate::welcome::ui::scenes) fn code_lines_marked(
    lines: &[CodeLine],
    first: usize,
    current: Option<usize>,
    problem: Option<(usize, usize, usize)>,
    cx: &App,
) -> Div {
    let theme = Theme::get(cx);
    let ui = theme.ui;
    div()
        .pt(px(CODE_TOP))
        .flex()
        .flex_col()
        .font_family(theme::code_font())
        .text_size(px(SCENE_CODE))
        .line_height(px(SCENE_LINE_HEIGHT))
        .children(lines.iter().enumerate().map(|(index, line)| {
            let mut column = 0;
            let pieces = line.iter().map(|(scope, text)| {
                let style = scope.and_then(|scope| theme.style_for(scope));
                let start = column;
                column += text.chars().count();
                let marked = problem
                    .is_some_and(|(at, from, _)| at == index && from >= start && from < column);
                div()
                    .flex_none()
                    .text_color(style.map_or(ui.foreground, |style| style.color))
                    .when(style.is_some_and(|style| style.bold), |piece| {
                        piece.font_weight(FontWeight::BOLD)
                    })
                    .when(style.is_some_and(|style| style.italic), |piece| {
                        piece.italic()
                    })
                    .when(marked, |piece| {
                        piece
                            .underline()
                            .text_decoration_wavy()
                            .text_decoration_1()
                            .text_decoration_color(ui.error)
                    })
                    .child(text.to_string())
            });
            div()
                .h(px(SCENE_LINE_HEIGHT))
                .flex()
                .items_center()
                .whitespace_nowrap()
                .when(current == Some(index), |line| line.bg(ui.current_line))
                .child(
                    div()
                        .w(px(GUTTER_WIDTH))
                        .pr(px(12.))
                        .flex()
                        .justify_end()
                        .flex_none()
                        .text_color(ui.dim)
                        .child((first + index).to_string()),
                )
                .children(pieces)
        }))
}

/// Where column `column` of [`code_lines`] starts, from the island's inner left edge.
pub fn code_x(column: usize) -> f32 {
    GUTTER_WIDTH + CODE_ADVANCE * column as f32
}

/// Where line `line` of [`code_lines`] starts, from the top of the code (under the tab bar).
pub fn code_y(line: usize) -> f32 {
    CODE_TOP + SCENE_LINE_HEIGHT * line as f32
}

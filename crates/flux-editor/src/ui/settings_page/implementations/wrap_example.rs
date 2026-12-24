use gpui::prelude::*;
use gpui::{Div, div, px};

use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::settings::EditorSettings;
use flux_base::theme::{self, UiColors};

/// The spaces the example's lines begin with.
const INDENT: usize = 4;

/// Two wrapped lines, the first one under the caret, as the editor draws them with these settings.
pub(in crate::ui::settings_page) fn wrap_example(editor: &EditorSettings, ui: UiColors) -> Div {
    let indent = if editor.soft_wrap_indent {
        INDENT + editor.soft_wrap_extra_indent as usize
    } else {
        0
    };
    let sign = |shown: bool, sign: &'static str| {
        div()
            .flex_none()
            .px(px(3.))
            .text_color(if shown {
                ui.accent_text
            } else {
                gpui::transparent_black()
            })
            .child(sign)
    };
    let row = |number: Option<u32>, current: bool| {
        div()
            .w_full()
            .h(px(20.))
            .px_3()
            .flex()
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap()
            .when(current, |row| row.bg(ui.hover))
            .child(
                div()
                    .flex_none()
                    .w(px(30.))
                    .text_color(ui.dim)
                    .children(number.map(|number| number.to_string())),
            )
    };
    let line = |number: u32, first: &'static str, rest: &'static str, current: bool| {
        let signs = current || !editor.soft_wrap_signs_current_line_only;
        [
            row(Some(number), current)
                .child(format!("  - {first}"))
                .child(sign(signs, "⤶")),
            row(None, current)
                .child(" ".repeat(indent))
                .child(sign(signs, "⤷"))
                .child(rest),
        ]
    };
    div()
        .w_full()
        .py_2()
        .rounded(px(ui::RADIUS_MD))
        .border_1()
        .border_color(ui.island_border)
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_soft)
        .children(line(
            7,
            tr("The accent of the light theme is checked on white"),
            tr("and on the silver frame."),
            true,
        ))
        .children(line(
            8,
            tr("The dark theme keeps the same indents"),
            tr("and the height of the lines."),
            false,
        ))
}

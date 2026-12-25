//! What the pictures are made of: the strip of tools, rows, lines of code.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, Hsla, SharedString, div, px};

use crate::base::components as ui;
use crate::base::icons::{self, IconName, glyph, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::appearance_settings::code_pieces;

/// A line of code by its pieces, with the scopes of the highlighting.
type CodeLine = &'static [(Option<&'static str>, &'static str)];

/// The file the pictures show: `palette.rs` of a small project.
const PALETTE: [CodeLine; 10] = [
    &[
        (Some("keyword"), "use crate"),
        (None, "::theme::"),
        (Some("type"), "Theme"),
        (None, ";"),
    ],
    &[
        (Some("keyword"), "use super"),
        (None, "::color::"),
        (Some("type"), "Color"),
        (None, ";"),
    ],
    &[],
    &[
        (Some("attribute"), "#[derive("),
        (Some("type"), "Clone, Debug"),
        (Some("attribute"), ")]"),
    ],
    &[
        (Some("keyword"), "pub struct "),
        (Some("type"), "Palette"),
        (None, " {"),
    ],
    &[
        (Some("keyword"), "    pub "),
        (None, "background: "),
        (Some("type"), "Color"),
        (None, ","),
    ],
    &[
        (Some("keyword"), "    pub "),
        (None, "surface: "),
        (Some("type"), "Color"),
        (None, ","),
    ],
    &[
        (Some("keyword"), "    pub "),
        (None, "accent: "),
        (Some("type"), "Color"),
        (None, ","),
    ],
    &[
        (Some("keyword"), "    pub "),
        (None, "text: "),
        (Some("type"), "Color"),
        (None, ","),
    ],
    &[(None, "}")],
];

/// The icons in the pictures.
const ICON: f32 = 13.;

/// The frame of a small window: the strip with `tools`, the `open` one in the accent, on its left.
pub(super) fn window(tools: &[IconName], open: usize, radius: f32, ui: UiColors) -> Div {
    let tools = tools.iter().enumerate().map(|(index, name)| {
        let color = if index == open {
            ui.accent_text
        } else {
            ui.text_muted
        };
        icon(*name, color).size(px(ICON))
    });
    div()
        .relative()
        .w_full()
        .p(px(6.))
        .flex()
        .gap(px(6.))
        .rounded(px(radius))
        .border_1()
        .border_color(ui.island_border)
        .bg(solid(ui.frame))
        .overflow_hidden()
        .whitespace_nowrap()
        .child(
            div()
                .flex_none()
                .px(px(3.))
                .py(px(6.))
                .flex()
                .flex_col()
                .gap(px(11.))
                .children(tools),
        )
}

/// A panel beside the middle of the window.
pub(super) fn side(title: &'static str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .w(gpui::relative(0.35))
        .h_full()
        .p(px(7.))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(ui::RADIUS_SM - 1.))
        .bg(solid(ui.frame).blend(ui.island))
        .child(
            div()
                .px(px(6.))
                .pt(px(2.))
                .pb(px(5.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}

/// The middle of the window.
pub(super) fn pane(ui: UiColors) -> Div {
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .p(px(7.))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(ui::RADIUS_SM - 1.))
        .bg(solid(ui.editor))
        .text_color(ui.text_soft)
}

/// A line of a panel or a menu: its icon and its text; what is added after them stands at the right.
pub(super) fn row(
    icon: AnyElement,
    text: impl Into<SharedString>,
    chosen: bool,
    ui: UiColors,
) -> Div {
    div()
        .flex_none()
        .w_full()
        .min_h(px(22.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_XS))
        .when(chosen, |row| row.bg(ui.accent_soft))
        .child(icon)
        .child(div().flex_1().min_w_0().truncate().child(text.into()))
}

pub(super) fn sign(name: IconName, color: Hsla) -> AnyElement {
    icon(name, color).size(px(ICON)).into_any_element()
}

/// The mark of an agent; Claude's in its own color.
pub(super) fn agent(name: IconName, ui: UiColors) -> AnyElement {
    let color = match name {
        IconName::Claude => ui.claude,
        _ => ui.text_soft,
    };
    glyph(name, color, ICON)
}

pub(super) fn file(name: &str, ui: UiColors) -> AnyElement {
    let icon = icons::file_icon(name, &ui).render();
    icon.size(px(ICON)).into_any_element()
}

/// The first `lines` of the file, in the font and the colors of the code.
pub(super) fn code(lines: usize, size: f32, cx: &App) -> Div {
    let theme = Theme::get(cx);
    let lines = PALETTE
        .iter()
        .take(lines)
        .map(|line| code_line(code_pieces(theme, line), size));
    code_font(size).children(lines)
}

/// Text in the font of the code.
pub(super) fn code_font(size: f32) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .font_family(theme::code_font())
        .text_size(px(size))
}

pub(super) fn code_line(pieces: Vec<Div>, size: f32) -> Div {
    div()
        .h(px((size * 1.7).round()))
        .flex()
        .items_center()
        .children(pieces)
}

/// What a glass surface looks like on a window without glass.
pub(super) fn solid(color: Hsla) -> Hsla {
    Hsla { a: 1., ..color }
}

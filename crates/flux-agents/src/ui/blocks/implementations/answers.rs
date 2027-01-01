use gpui::prelude::*;
use gpui::{AnyElement, Div, ElementId, FontWeight, Hsla, SharedString, Stateful, div, px};

use crate::ui::blocks::AnswerLook;
use flux_base::components::RADIUS_MD;
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// The height of an answer button.
const ANSWER_HEIGHT: f32 = 32.;

/// Who asks and what about: "Run the command?", and dimly the agent and its mode.
pub(crate) fn ask_head(
    glyph: IconName,
    color: Hsla,
    title: impl Into<SharedString>,
    meta: Option<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(px(theme::TEXT_MD))
        .child(icon(glyph, color).size(px(15.)))
        .child(
            div()
                .flex_none()
                .max_w_full()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(title.into()),
        )
        .children(meta.map(|meta| {
            div()
                .min_w_0()
                .truncate()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(meta)
        }))
}

/// The row of answer buttons; it wraps when they don't fit.
pub(crate) fn answer_row() -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(8.))
}

/// One answer. The caller adds the click and the tooltip with its key.
pub(crate) fn answer_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    look: AnswerLook,
    ui: UiColors,
) -> Stateful<Div> {
    answer_with(id, None, label, look, ui)
}

/// The same with a mark before its label: a star on the recommended one.
pub(crate) fn answer_with(
    id: impl Into<ElementId>,
    mark: Option<AnyElement>,
    label: impl Into<SharedString>,
    look: AnswerLook,
    ui: UiColors,
) -> Stateful<Div> {
    let (background, border, text) = match look {
        AnswerLook::Recommended => (ui.accent, ui.accent, ui.accent_label()),
        AnswerLook::Plain => (ui.editor, ui.divider, ui.foreground),
        AnswerLook::Quiet => (
            gpui::transparent_black(),
            gpui::transparent_black(),
            ui.text_soft,
        ),
    };
    let hovered = match look {
        AnswerLook::Recommended => motion::mix(ui.accent, gpui::black(), 0.07),
        AnswerLook::Plain | AnswerLook::Quiet => background.blend(ui.hover),
    };
    div()
        .id(id)
        .max_w_full()
        .min_h(px(ANSWER_HEIGHT))
        .px(px(13.))
        .py(px(5.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(border)
        .bg(background)
        .text_size(px(theme::TEXT_MD))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .cursor_pointer()
        .hover(move |style| style.bg(hovered))
        .active(motion::press)
        .children(mark)
        // One line: gpui keeps the narrowest wrap it measured, and a wrapped label in a row that
        // wraps itself stayed a letter wide. The caller's tooltip has the whole text.
        .whitespace_nowrap()
        .overflow_hidden()
        .child(div().min_w_0().truncate().child(label.into()))
}

/// The strip several answers are picked on: `(id, label, picked, recommended)` each. The caller
/// adds the clicks to what `tie` returns.
pub(crate) fn answer_strip(
    options: impl IntoIterator<Item = (ElementId, SharedString, bool, bool)>,
    ui: UiColors,
    mut tie: impl FnMut(usize, Stateful<Div>) -> Stateful<Div>,
) -> Div {
    let option = |(index, (id, label, picked, recommended)): (
        usize,
        (ElementId, SharedString, bool, bool),
    )| {
        let (glyph, color) = match picked {
            true => (IconName::Check, ui.accent),
            false => (IconName::Plus, ui.text_muted),
        };
        let cell: Stateful<Div> = div()
            .id(id)
            .max_w_full()
            .min_h(px(34.))
            .pl(px(11.))
            .pr(px(14.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(7.))
            .when(index > 0, |cell| cell.border_l_1().border_color(ui.divider))
            .cursor_pointer()
            .text_color(if picked { ui.foreground } else { ui.text_soft })
            .when(picked, |cell| {
                cell.bg(ui.accent_soft).font_weight(FontWeight::MEDIUM)
            })
            .when(!picked, |cell| cell.hover(move |style| style.bg(ui.hover)))
            .child(icon(glyph, color).size(px(14.)))
            .whitespace_nowrap()
            .overflow_hidden()
            .child(label)
            .when(recommended, |cell| {
                cell.child(icon(IconName::Star, ui.accent).size(px(12.)))
            });
        tie(index, cell)
    };
    let cells: Vec<_> = options.into_iter().enumerate().map(option).collect();
    div().w_full().min_w_0().flex().child(
        div()
            .max_w_full()
            .flex()
            .flex_wrap()
            .overflow_hidden()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.editor)
            .text_size(px(theme::TEXT_MD))
            .children(cells),
    )
}

//! What a surface says about itself: a tag, a meter, a notice, the empty and the loading states.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, Div, FontWeight, Hsla, IntoElement, SharedString, div, px,
    relative,
};

use crate::icons::{IconName, icon};
use crate::motion;
use crate::theme::{self, UiColors};
use crate::ui::components::{NoticeKind, RADIUS_MD, RADIUS_XS};

/// The text of an empty state is not wider: it stays a short paragraph in a wide island.
const EMPTY_WIDTH: f32 = 380.;

/// A short neutral label in a box: a kind, a version, a branch.
pub fn tag(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(19.))
        .px_1p5()
        .flex()
        .items_center()
        .whitespace_nowrap()
        .rounded(px(RADIUS_XS))
        .bg(ui.pressed)
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.text_soft)
        .child(text.into())
}

/// How much of something is used: `share` (0 to 1) of the bar in `color`.
pub fn meter(share: f32, color: Hsla, ui: UiColors) -> Div {
    // Not a number (nothing of nothing) is nothing.
    let share = if share.is_nan() { 0. } else { share };
    div()
        .w_full()
        .min_w(px(80.))
        .h(px(5.))
        .overflow_hidden()
        .rounded(px(3.))
        .bg(ui.pressed)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(px(3.))
                .bg(color),
        )
}

/// A line of text that is still loading, `width` px wide: a bar breathing quietly, still with the
/// animations off.
pub fn skeleton(width: f32, ui: UiColors) -> impl IntoElement {
    let bar = div()
        .flex_none()
        .w(px(width))
        .max_w_full()
        .h(px(11.))
        .rounded(px(RADIUS_XS))
        .bg(ui.pressed);
    if !motion::enabled() {
        return bar.into_any_element();
    }
    // One id for all: the bars of a list breathe together.
    bar.with_animation(
        "skeleton",
        Animation::new(Duration::from_millis(1400)).repeat(),
        |bar, delta| bar.opacity(0.45 + 0.55 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

/// Nothing to show here: an icon, what it is, and what to do about it. The caller sizes the place
/// it is in the middle of (`size_full`, `flex_1`) and may add a button as a child.
pub fn empty_state(
    name: IconName,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    let detail = detail.into();
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .px_6()
        .py_10()
        .text_center()
        .text_color(ui.text_muted)
        .child(icon(name, ui.dim).size(px(28.)))
        .child(
            div()
                .max_w(px(EMPTY_WIDTH))
                .text_size(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(title.into()),
        )
        .when(!detail.is_empty(), |state| {
            state.child(
                div()
                    .max_w(px(EMPTY_WIDTH))
                    .text_size(px(13.))
                    .child(detail),
            )
        })
}

/// A message inside a page or a window, in the color of its kind. A button may be added as a child.
pub fn notice(kind: NoticeKind, text: impl Into<SharedString>, ui: UiColors) -> Div {
    notice_with(kind, text.into(), ui)
}

/// A [`notice`] that says more than a line: a title, what to do, the buttons under them.
pub fn notice_with(kind: NoticeKind, content: impl IntoElement, ui: UiColors) -> Div {
    let (glyph, color) = kind.look(ui);
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(10.))
        .px_3()
        .py(px(10.))
        .rounded(px(RADIUS_MD))
        .bg(UiColors::tint(color, 0.09))
        .border_1()
        .border_color(UiColors::tint(color, 0.27))
        .text_size(px(13.))
        .text_color(ui.foreground)
        .child(
            div()
                .flex_none()
                .pt(px(2.))
                .child(icon(glyph, color).size(px(16.))),
        )
        .child(div().flex_1().min_w_0().child(content))
}

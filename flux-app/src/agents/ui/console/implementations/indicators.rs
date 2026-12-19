use std::time::Duration;

use gpui::prelude::*;
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, div, px};

use crate::agents;
use crate::base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use crate::base::motion;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// An unloaded session: a hollow, dim ring.
pub(in crate::agents::ui::console) fn hollow_dot(ui: UiColors) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(7.))
        .rounded(px(4.))
        .border_1()
        .border_color(ui.dim)
}

/// An install option: its name, the command (code font), and "Type in Terminal".
pub(in crate::agents::ui::console) fn install_option(
    index: usize,
    title: &'static str,
    command: &'static str,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .w_full()
        .p_2p5()
        .flex()
        .flex_col()
        .gap_1p5()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(ui.island_border)
        .text_left()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                // A long name wraps; the button keeps its size.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(theme::TEXT_SM))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(ui.foreground)
                        .child(title),
                )
                .child(
                    ui::text_button(("claude-install", index), tr("Type in Terminal"), false, ui)
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(
                                Box::new(agents::TypeInTerminal(command.to_string())),
                                cx,
                            )
                        }),
                ),
        )
        .child(
            div()
                .px_2()
                .py_1()
                .rounded(px(RADIUS_SM))
                .bg(ui.input_background)
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(command),
        )
}

/// A pulsing dot while `claude` (or the country) is looked for; a still one with the animations
/// off.
pub(in crate::agents::ui::console) fn spinner_dot(ui: UiColors) -> AnyElement {
    let dot = div().size(px(9.)).rounded(px(5.)).bg(ui.accent);
    if !motion::enabled() {
        return dot.into_any_element();
    }
    dot.with_animation(
        "claude-checking",
        Animation::new(Duration::from_millis(900)).repeat(),
        |dot, delta| dot.opacity(0.3 + 0.7 * (1. - (2. * delta - 1.).abs())),
    )
    .into_any_element()
}

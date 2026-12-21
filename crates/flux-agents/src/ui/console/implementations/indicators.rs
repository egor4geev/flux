use std::time::Duration;

use gpui::prelude::*;
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, SharedString, div, px};

use crate as agents;
use crate::model::console::AggregateStatus;
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// An unloaded session: a hollow, dim ring.
pub(in crate::ui::console) fn hollow_dot(ui: UiColors) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(7.))
        .rounded(px(4.))
        .border_1()
        .border_color(ui.dim)
}

/// An install option: its name, the command (code font), and "Type in Terminal".
pub(in crate::ui::console) fn install_option(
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
pub(in crate::ui::console) fn spinner_dot(ui: UiColors) -> AnyElement {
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

/// Bubbled aggregate status badges shown on collapsed folders, closed `History (N)` rows, and
/// collapsed parent subagent chips.
pub(in crate::ui::console) fn aggregate_badges(
    agg: &AggregateStatus,
    prefix: &str,
    key: &str,
    ui: UiColors,
) -> Option<AnyElement> {
    if !agg.has_indicator() {
        return None;
    }
    let mut badges: Vec<AnyElement> = Vec::new();
    if agg.any_waiting_permission {
        badges.push(
            div()
                .id(SharedString::from(format!("{prefix}-perm-{key}")))
                .flex_none()
                .h(px(16.))
                .px(px(4.))
                .rounded(px(RADIUS_SM))
                .bg(UiColors::tint(ui.warning, 0.16))
                .flex()
                .items_center()
                .justify_center()
                .tooltip(ui::tooltip(tr("Waiting for permission"), None))
                .child(icon(IconName::Shield, ui.warning).size(px(11.)))
                .into_any_element(),
        );
    }
    if agg.any_waiting_question {
        badges.push(
            div()
                .id(SharedString::from(format!("{prefix}-question-{key}")))
                .flex_none()
                .h(px(16.))
                .px(px(4.))
                .rounded(px(RADIUS_SM))
                .bg(UiColors::tint(ui.warning, 0.16))
                .flex()
                .items_center()
                .justify_center()
                .tooltip(ui::tooltip(tr("Waiting for answer"), None))
                .child(icon(IconName::Question, ui.warning).size(px(11.)))
                .into_any_element(),
        );
    }
    if agg.any_working {
        let dot = div().size(px(7.)).rounded(px(4.)).bg(ui.accent);
        let animated = if motion::enabled() {
            dot.with_animation(
                SharedString::from(format!("{prefix}-work-anim-{key}")),
                Animation::new(Duration::from_millis(900)).repeat(),
                |dot, delta| dot.opacity(0.35 + 0.65 * (1. - (2. * delta - 1.).abs())),
            )
            .into_any_element()
        } else {
            dot.into_any_element()
        };
        badges.push(
            div()
                .id(SharedString::from(format!("{prefix}-work-{key}")))
                .flex_none()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .tooltip(ui::tooltip(tr("Working"), None))
                .child(animated)
                .into_any_element(),
        );
    } else if !agg.any_waiting_permission && !agg.any_waiting_question && agg.any_unseen {
        badges.push(
            div()
                .id(SharedString::from(format!("{prefix}-unseen-{key}")))
                .flex_none()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .tooltip(ui::tooltip(tr("Done"), None))
                .child(div().size(px(7.)).rounded(px(4.)).bg(ui.success))
                .into_any_element(),
        );
    }
    if badges.is_empty() {
        return None;
    }
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .children(badges)
            .into_any_element(),
    )
}

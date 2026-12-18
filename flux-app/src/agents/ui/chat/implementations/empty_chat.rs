use gpui::prelude::*;
use gpui::{div, px};

use crate::base::components as ui;
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// A draft with no agent connected (none turned on, installed and signed in): what to do about it
/// instead of a choice between agents that can't start.
pub(in crate::agents::ui::chat) fn render_no_agents(ui: UiColors) -> gpui::AnyElement {
    let button = |button: gpui::Stateful<gpui::Div>, action: Box<dyn gpui::Action>| {
        button.on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
    };
    draft_screen(
        div()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(ui.dim)
                .child(tr("NEW SESSION · DRAFT")),
        )
        .child(
            div()
                .text_size(px(theme::TEXT_XL))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .text_center()
                .child(tr("No agents connected")),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .text_center()
                .line_height(px(20.))
                .child(tr(
                    "Connect Claude Code, Google Gemini or ChatGPT in Agents Settings, or install an agent and check again.",
                )),
        )
        .child(
            div()
                .mt_2()
                .flex()
                .gap_2()
                .child(button(
                    ui::primary_button("draft-agents-settings", tr("Agents Settings…"), true, ui),
                    Box::new(crate::agents::OpenSettings),
                ))
                .child(button(
                    ui::text_button("draft-check-again", tr("Check Again"), false, ui),
                    Box::new(crate::agents::CheckAgain),
                )),
        ),
    )
}

/// The draft screen's column: centered while it fits; in a short window it scrolls from its top
/// instead of spilling over the tabs and the message field (auto margins — `justify_center` would
/// push its top out of reach).
pub(crate) fn draft_screen(column: gpui::Div) -> gpui::AnyElement {
    div()
        .id("claude-draft")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .child(
            column
                .my_auto()
                .w_full()
                .px_6()
                .py_4()
                .flex()
                .flex_col()
                .items_center()
                .gap_3(),
        )
        .into_any_element()
}

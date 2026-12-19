use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, Hsla, SharedString, div, px};

use crate::agents::model::transcript::clip_lines;
use crate::agents::ui::transcript::{CLIP_LINES, ROW_HEIGHT, code_box};
use crate::base::components::{self as ui, RADIUS_MD};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};

pub(in crate::agents::ui::transcript) fn note(text: &str, color: Hsla) -> gpui::Div {
    div()
        .text_size(px(theme::TEXT_XS))
        .text_color(color)
        .child(text.to_string())
}

pub(in crate::agents::ui::transcript) fn notice_row(
    name: IconName,
    label: impl Into<SharedString>,
    color: Hsla,
    ui: UiColors,
) -> AnyElement {
    div()
        .min_h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(theme::TEXT_SM))
        .text_color(if color == ui.dim {
            ui.dim
        } else {
            ui.text_muted
        })
        .child(
            div()
                .flex_none()
                .w(px(16.))
                .flex()
                .justify_center()
                .child(icon(name, color).size(px(13.))),
        )
        .child(div().min_w_0().child(label.into()))
        .into_any_element()
}

/// A line across the conversation with a label in the middle.
pub(in crate::agents::ui::transcript) fn separator(label: String, ui: UiColors) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_size(px(theme::TEXT_XS))
        .text_color(ui.dim)
        .child(div().flex_1().h(px(1.)).bg(ui.divider))
        .child(label)
        .child(div().flex_1().h(px(1.)).bg(ui.divider))
        .into_any_element()
}

/// A button of a notice: its label and the action it dispatches.
pub(in crate::agents::ui::transcript) type NoticeAction =
    Option<(SharedString, Box<dyn gpui::Action>)>;

/// A box for something that went wrong: a title, an explanation, details in the code font, an
/// action button.
pub(in crate::agents::ui::transcript) fn callout(
    name: IconName,
    title: String,
    body: Option<SharedString>,
    details: Option<String>,
    color: Hsla,
    action: NoticeAction,
    ui: UiColors,
) -> AnyElement {
    let action = action.map(|(label, action)| {
        ui::primary_button("claude-notice-action", label, true, ui)
            .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
            .into_any_element()
    });
    callout_box(
        icon(name, color).size(px(14.)).into_any_element(),
        title,
        body,
        details,
        color,
        action,
        ui,
    )
}

/// [`callout`] with any mark before the title (a country's flag) and any button.
pub(in crate::agents::ui::transcript) fn callout_box(
    lead: AnyElement,
    title: String,
    body: Option<SharedString>,
    details: Option<String>,
    color: Hsla,
    action: Option<AnyElement>,
    ui: UiColors,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .p(px(10.))
        .rounded(px(RADIUS_MD))
        .bg(UiColors::tint(color, 0.08))
        .border_1()
        .border_color(UiColors::tint(color, 0.3))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(theme::TEXT_SM))
                .font_weight(FontWeight::MEDIUM)
                .child(lead)
                .child(title),
        )
        .children(body.map(|body| {
            div()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(body)
        }))
        .children(details.map(|details| {
            let (shown, _) = clip_lines(&details, CLIP_LINES);
            code_box(shown, ui.text_muted, ui)
        }))
        .children(action.map(|action| div().flex().child(action)))
        .into_any_element()
}

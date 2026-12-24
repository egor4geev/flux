use gpui::prelude::*;
use gpui::{AnyElement, FontWeight, Hsla, SharedString, div, px};

use crate::model::transcript::clip_lines;
use crate::ui::transcript::{CARD_RADIUS, CLIP_LINES, ROW_HEIGHT, code_box};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

pub(in crate::ui::transcript) fn note(text: &str, color: Hsla) -> gpui::Div {
    div()
        .text_size(px(theme::TEXT_XS))
        .text_color(color)
        .child(text.to_string())
}

pub(in crate::ui::transcript) fn notice_row(
    name: IconName,
    label: impl Into<SharedString>,
    color: Hsla,
    ui: UiColors,
) -> AnyElement {
    let text = if color == ui.dim {
        ui.dim
    } else {
        ui.text_muted
    };
    notice_line(
        icon(name, color).size(px(13.)).into_any_element(),
        label,
        text,
    )
}

/// A quiet line of what happened: a mark (an icon, a country's flag) and the words.
pub(in crate::ui::transcript) fn notice_line(
    mark: AnyElement,
    label: impl Into<SharedString>,
    color: Hsla,
) -> AnyElement {
    div()
        .w_full()
        .min_w_0()
        .min_h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(theme::TEXT_SM))
        .text_color(color)
        .child(
            div()
                .flex_none()
                .w(px(16.))
                .flex()
                .justify_center()
                .child(mark),
        )
        // The row's rest: a text that only may shrink is measured with a letter per line.
        .child(div().flex_1().min_w_0().child(label.into()))
        .into_any_element()
}

/// A line across the conversation with a label in the middle.
pub(in crate::ui::transcript) fn separator(label: String, ui: UiColors) -> AnyElement {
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

/// A box for something that went wrong: a mark (a country's flag) and a title, an explanation,
/// details in the code font, buttons.
pub(in crate::ui::transcript) fn callout_box(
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
        .px(px(12.))
        .py(px(10.))
        .rounded(px(CARD_RADIUS))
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

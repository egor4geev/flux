use gpui::prelude::*;
use gpui::{
    BoxShadow, Div, ElementId, FontWeight, Hsla, MouseButton, SharedString, Stateful, div, point,
    px,
};

use crate::model::flow_list::StatusTone;
use flux_base::components as ui;
use flux_base::icons::{IconName, icon};
use flux_base::settings::UiStyle;
use flux_base::theme::{self, UiColors};

/// Something that floats over the canvas (the dock, a draft to approve): the mouse over it does
/// nothing to the canvas.
pub(in crate::ui) fn floating_bar(style: UiStyle, ui: UiColors) -> Div {
    div()
        .occlude()
        .rounded(px(12.))
        .border_1()
        .border_color(ui.elevated_border)
        .bg(ui.elevated)
        .shadow(match style {
            UiStyle::Islands => vec![BoxShadow {
                color: UiColors::tint(ui.shadow, 0.16),
                offset: point(px(0.), px(6.)),
                blur_radius: px(22.),
                spread_radius: px(0.),
            }],
            UiStyle::Flat => ui::island_shadow(ui),
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
}

/// The thin line between groups of buttons.
pub(super) fn bar_divider(ui: UiColors) -> Div {
    div().flex_none().w(px(1.)).h(px(18.)).bg(ui.divider)
}

/// A flat button of the dock and of the header: an icon, a label or both.
pub(super) fn bar_button(
    id: impl Into<ElementId>,
    glyph: Option<IconName>,
    label: Option<SharedString>,
    on: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let color = if on { ui.accent_text } else { ui.text_soft };
    div()
        .id(id)
        .flex_none()
        .h(px(30.))
        .min_w(px(30.))
        .px(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .text_size(px(theme::TEXT_SM + 0.5))
        .text_color(color)
        .whitespace_nowrap()
        .cursor_pointer()
        .when(on, |button| button.bg(ui.accent_soft))
        .when(!on, |button| {
            button.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        })
        .children(glyph.map(|glyph| icon(glyph, color).size(px(15.))))
        .children(label)
}

/// The title over a part of a list.
pub(super) fn list_section(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .pt(px(12.))
        .px(px(9.))
        .pb(px(5.))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.text_muted)
        .child(text.into())
}

/// What a list says when it has nothing to show.
pub(super) fn list_note(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .px(px(9.))
        .py(px(6.))
        .text_size(px(theme::TEXT_SM))
        .line_height(px(17.))
        .text_color(ui.text_muted)
        .child(text.into())
}

/// The color of a status line.
pub(super) fn tone_color(tone: StatusTone, ui: UiColors) -> Hsla {
    match tone {
        StatusTone::Quiet => ui.text_muted,
        StatusTone::Good => ui.success,
        StatusTone::Waiting => ui.warning,
        StatusTone::Bad => ui.error,
    }
}

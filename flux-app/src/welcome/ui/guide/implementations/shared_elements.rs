use gpui::prelude::*;
use gpui::{BoxShadow, Div, ElementId, FontWeight, SharedString, Stateful, div, point, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};

/// A slide's heading, the same on every setup and tour slide: the eyebrow (the chapter and the
/// step), the title, a sentence or two.
pub fn heading(
    eyebrow: impl Into<SharedString>,
    title: impl Into<SharedString>,
    lead: impl Into<SharedString>,
    ui: UiColors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_size(px(theme::TEXT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.accent_text)
                .child(eyebrow.into().to_uppercase()),
        )
        .child(
            div()
                .text_size(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(21.))
                .text_color(ui.text_muted)
                .child(lead.into()),
        )
}

/// The guide's main button: solid accent, larger than a window's `ui::primary_button` — the one
/// thing to press on a slide (Continue, Get Started, Open Folder…). `icon` goes after the label.
pub fn cta_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<IconName>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .px(px(16.))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(ui::RADIUS_MD))
        .bg(ui.accent)
        .text_color(ui.on_accent)
        .text_size(px(theme::TEXT_MD))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .shadow(vec![BoxShadow {
            color: UiColors::tint(ui.accent, 0.35),
            offset: point(px(0.), px(4.)),
            blur_radius: px(14.),
            spread_radius: px(-4.),
        }])
        .hover(move |style| style.opacity(0.9))
        .active(move |style| style.opacity(0.8))
        .child(label.into())
        .children(icon_name.map(|name| icon(name, ui.on_accent).size(px(14.))))
}

/// A quiet button of the guide's bar: text without a border (Back, Skip); `icon` goes before it.
pub fn ghost_button(
    id: impl Into<ElementId>,
    icon_name: Option<IconName>,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(ui::RADIUS_MD))
        .text_color(ui.text_muted)
        .text_size(px(theme::TEXT_MD))
        .cursor_pointer()
        .group("welcome-ghost")
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(move |style| style.bg(ui.pressed))
        .children(icon_name.map(|name| {
            icon(name, ui.text_muted)
                .size(px(14.))
                .group_hover("welcome-ghost", move |style| {
                    style.text_color(ui.foreground)
                })
        }))
        .child(label.into())
}

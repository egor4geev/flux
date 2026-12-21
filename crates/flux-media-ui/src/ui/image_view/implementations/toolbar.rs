use gpui::prelude::*;
use gpui::{App, SharedString, Window, div, px};

use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::theme::{self, UiColors};

/// Text | Preview — an SVG file's two views; `text` — which one is in sight. The SVG editor's bar
/// in the workspace shows the same pair.
pub fn svg_switch(
    id: &'static str,
    text: bool,
    ui: UiColors,
    on_text: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    on_preview: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let segment = move |label: SharedString, on: bool| {
        div()
            .h(px(22.))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_XS))
            .text_size(px(theme::TEXT_SM))
            .when(on, |segment| {
                segment.bg(ui.pressed).text_color(ui.foreground)
            })
            .when(!on, |segment| {
                segment
                    .text_color(ui.text_muted)
                    .cursor_pointer()
                    .hover(move |style| style.text_color(ui.foreground))
            })
            .child(label)
    };
    div()
        .id(id)
        .flex_none()
        .p(px(2.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_color(ui.input_border)
        .child(
            segment(tr("Text").into(), text)
                .id(SharedString::from(format!("{id}-text")))
                .on_click(on_text),
        )
        .child(
            segment(tr("Preview").into(), !text)
                .id(SharedString::from(format!("{id}-preview")))
                .on_click(on_preview),
        )
}

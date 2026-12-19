use gpui::prelude::*;
use gpui::{App, SharedString, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::{self, UiColors};
use crate::i18n::{tr, trf};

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

/// "12 KB", "1.4 MB", "830 B".
pub(in crate::media::ui::image_view) fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    let value = bytes as f64;
    if value < KB {
        trf("{0} B", &[&bytes.to_string()])
    } else if value < KB * KB {
        trf("{0} KB", &[&format!("{:.0}", value / KB)])
    } else {
        trf("{0} MB", &[&format!("{:.1}", value / KB / KB)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_short() {
        assert_eq!(format_size(830), "830 B");
        assert_eq!(format_size(12 * 1024), "12 KB");
        assert_eq!(format_size(3 * 1024 * 1024 / 2), "1.5 MB");
    }
}

//! Small parts: badges, section labels, dividers, the hint bar, tooltips.

use gpui::prelude::*;
use gpui::{AnyView, App, Div, Hsla, SharedString, Window, div, px};

use crate::theme::{self, UiColors};
use crate::ui::components::{Tooltip, keys};

/// Badge: a number or a short label in `color` on a backdrop of the same hue.
pub fn badge(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .flex_none()
        .h(px(18.))
        .px_1p5()
        .flex()
        .items_center()
        .rounded(px(9.))
        .bg(UiColors::tint(color, 0.16))
        .text_size(px(theme::TEXT_XS))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(on_tint(color))
        .child(text.into())
}

/// A tone as the text on its own tint. The tones of a light theme are dark; their tint takes some of the
/// contrast, so they go a little darker. Those of a dark theme read on theirs.
fn on_tint(color: Hsla) -> Hsla {
    if color.l < 0.5 {
        return Hsla {
            l: color.l * 0.8,
            ..color
        };
    }
    color
}

/// Section label: small, semibold, muted.
pub fn section_label(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .text_size(px(theme::TEXT_XS))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(ui.text_muted)
        .child(text.into())
}

/// A horizontal divider inside an island or a panel.
pub fn divider(ui: UiColors) -> Div {
    div().flex_none().h(px(1.)).bg(ui.divider)
}

/// Popover footer: "↑↓ navigate · ↵ open · esc close".
pub fn hint_bar(hints: &[(&str, &str)], ui: UiColors) -> Div {
    div()
        .flex()
        .items_center()
        .gap_4()
        .text_size(px(theme::TEXT_SM))
        .children(hints.iter().map(|(shortcut, label)| {
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .child(keys(shortcut, ui))
                .child(div().text_color(ui.dim).child(label.to_string()))
        }))
}

/// Hover tooltip: text and, if there is one, a shortcut. For an element's `tooltip(..)`.
pub fn tooltip(
    text: impl Into<SharedString>,
    keys: Option<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| {
        let tooltip = Tooltip {
            text: text.clone(),
            keys: keys.clone(),
            handoff: window.tooltip_handoff(),
        };
        cx.new(|_| tooltip).into()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Hsla, rgb};

    use super::on_tint;

    #[test]
    fn a_tone_of_a_light_theme_is_darker_on_its_tint() {
        let light: Hsla = rgb(0x97590f).into();
        assert!(on_tint(light).l < light.l);
        let dark: Hsla = rgb(0xe5ac76).into();
        assert_eq!(on_tint(dark), dark);
    }
}

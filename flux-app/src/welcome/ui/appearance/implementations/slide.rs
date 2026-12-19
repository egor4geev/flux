use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px};

use crate::base::components as ui;
use crate::base::theme::Theme;
use crate::i18n::{tr, trf};
use crate::search::quick_switch;
use crate::welcome::ui::appearance::{
    read_catalog_themes, scale_section, style_section, themes_section,
};
use crate::welcome::ui::guide::{WelcomeGuide, heading};

pub fn render(
    _guide: &mut WelcomeGuide,
    window: &mut Window,
    cx: &mut Context<WelcomeGuide>,
) -> AnyElement {
    let ui = Theme::ui(cx);
    read_catalog_themes(cx);
    let lead = match ui::shortcut_for(&quick_switch::Toggle, cx) {
        Some(keys) => trf(
            "Everything changes at once — this window already shows your choice. Later: Settings → Appearance, or {0} Quick Switch.",
            &[&keys],
        ),
        None => tr(
            "Everything changes at once — this window already shows your choice. Later: Settings → Appearance.",
        )
        .to_string(),
    };
    div()
        .id("welcome-appearance")
        .size_full()
        .overflow_y_scroll()
        .px(px(36.))
        .pt(px(28.))
        .pb(px(24.))
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(heading(
            tr("Setup · Appearance"),
            tr("Make Flux Yours"),
            lead,
            ui,
        ))
        .child(themes_section(window, cx))
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(28.))
                .gap_y(px(22.))
                .child(style_section(cx))
                .child(scale_section(cx)),
        )
        .into_any_element()
}

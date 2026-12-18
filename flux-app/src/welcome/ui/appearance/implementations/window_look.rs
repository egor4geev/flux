use gpui::prelude::*;
use gpui::{ClickEvent, Context, Div, FontWeight, SharedString, div, px};

use crate::base::icons::{IconName, icon};
use crate::base::settings::{self, UiStyle};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{components as ui, ui_scale};
use crate::frame::appearance_settings::{STYLES, style_name, style_preview};
use crate::i18n::tr;
use crate::welcome::ui::guide::WelcomeGuide;

/// A card of the window's look.
const STYLE_CARD_WIDTH: f32 = 196.;

// --- The window's look and the scale ---

pub(in crate::welcome::ui::appearance) fn style_section(cx: &mut Context<WelcomeGuide>) -> Div {
    let ui = Theme::ui(cx);
    let current = ui::style(cx);
    // The small windows in the shown theme's own colors, glass included (the global theme's
    // surfaces are opaque while Flat is on).
    let shown = Theme::get(cx);
    let theme = theme::by_name(&shown.name, cx).unwrap_or_else(|| shown.clone());
    let cards = STYLES.into_iter().enumerate().map(|(index, style)| {
        let selected = style == current;
        div()
            .id(("welcome-style", index))
            .flex_none()
            .w(px(STYLE_CARD_WIDTH))
            .flex()
            .flex_col()
            .gap_1p5()
            .p_1p5()
            .rounded(px(ui::RADIUS_LG))
            .border_2()
            .border_color(if selected {
                ui.accent
            } else {
                ui.island_border
            })
            .when(selected, |card| card.bg(UiColors::tint(ui.accent, 0.06)))
            .cursor_pointer()
            .hover(move |card| card.bg(ui.hover))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                ui::set_style(style, cx);
                cx.notify();
            }))
            .child(style_preview(&theme, style))
            .child(
                div().px_1().pb_0p5().flex().flex_col().gap_0p5().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ui.foreground)
                                .child(style_name(style)),
                        )
                        .when(selected, |row| {
                            row.child(icon(IconName::Check, ui.accent_text).size(px(14.)))
                        }),
                ),
            )
            .tooltip(ui::tooltip(
                match style {
                    UiStyle::Islands => tr("Rounded panels on the window’s glass"),
                    UiStyle::Flat => tr("Panels edge to edge, divided by lines"),
                },
                None,
            ))
    });
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(ui::section_label(tr("Window Style"), ui))
        .child(div().flex().gap(px(10.)).children(cards))
}

pub(in crate::welcome::ui::appearance) fn scale_section(cx: &mut Context<WelcomeGuide>) -> Div {
    let ui = Theme::ui(cx);
    let scale = settings::ui_scale(cx);
    let steps = ui_scale::STEPS.iter().enumerate().map(|(index, value)| {
        let value = *value;
        let selected = (value - scale).abs() < 0.001;
        div()
            .id(("welcome-scale", index))
            .flex_none()
            .h(px(26.))
            .px(px(9.))
            .flex()
            .items_center()
            .justify_center()
            .whitespace_nowrap()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_size(px(theme::TEXT_SM + 0.5))
            .text_color(if selected {
                ui.foreground
            } else {
                ui.text_muted
            })
            .when(selected, |chip| {
                chip.bg(ui.list_selected).font_weight(FontWeight::SEMIBOLD)
            })
            .when(!selected, |chip| {
                chip.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            })
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                ui_scale::set(value, cx);
                cx.notify();
            }))
            .child(ui_scale::label(value))
    });
    let hints: Vec<(SharedString, &'static str)> = [
        (ui::shortcut_for(&ui_scale::ZoomIn, cx), tr("Zoom In")),
        (ui::shortcut_for(&ui_scale::ZoomOut, cx), tr("Zoom Out")),
    ]
    .into_iter()
    .filter_map(|(keys, label)| Some((keys?, label)))
    .collect();
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(ui::section_label(tr("Scale"), ui))
        .child(
            div().flex().child(
                div()
                    .flex()
                    .gap_0p5()
                    .p(px(3.))
                    .rounded(px(ui::RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .border_color(ui.input_border)
                    .children(steps),
            ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x_4()
                .gap_y_1()
                .text_size(px(theme::TEXT_SM))
                .children(hints.into_iter().map(|(keys, label)| {
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .child(ui::keys(&keys, ui))
                        .child(div().text_color(ui.dim).child(label))
                })),
        )
}

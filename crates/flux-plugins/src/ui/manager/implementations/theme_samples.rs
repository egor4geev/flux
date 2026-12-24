//! The color schemes a plugin brings, as small windows in their colors.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, Hsla, SharedString, div, px, relative};

use crate::base::components as ui;
use crate::base::theme::{self, Scheme, Theme, UiColors};
use crate::i18n::tr;

/// The schemes of the plugin, those that are turned on.
fn schemes_of(plugin: &str, cx: &App) -> Vec<Scheme> {
    theme::schemes(cx)
        .into_iter()
        .filter(|scheme| {
            scheme
                .plugin
                .as_ref()
                .is_some_and(|owner| owner.as_ref() == plugin)
        })
        .collect()
}

/// The plugin's schemes: each with its light and its dark side and Apply; nothing without themes.
pub(crate) fn theme_samples(plugin: &str, cx: &App) -> Option<Div> {
    let ui = Theme::ui(cx);
    let schemes = schemes_of(plugin, cx);
    if schemes.is_empty() {
        return None;
    }
    let chosen = theme::chosen(cx);
    let samples: Vec<Div> = schemes
        .into_iter()
        .map(|scheme| {
            let sides: Vec<Div> = [&scheme.light, &scheme.dark]
                .into_iter()
                .flatten()
                .filter_map(|name| theme::by_name(name, cx))
                .map(|theme| sample(&theme))
                .collect();
            let used = scheme.has(&chosen);
            let name = scheme.name.clone();
            let line = div()
                .flex()
                .items_center()
                .gap_3()
                .min_h(px(28.))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(way(scheme, used, ui));
            div()
                .flex()
                .flex_col()
                .gap(px(7.))
                .child(div().flex().gap(px(10.)).children(sides))
                .child(line)
        })
        .collect();
    Some(div().flex().flex_col().gap(px(14.)).children(samples))
}

/// Apply, or that the scheme is in use.
fn way(scheme: Scheme, used: bool, ui: UiColors) -> AnyElement {
    if used {
        return ui::badge(tr("In use"), ui.success).into_any_element();
    }
    ui::text_button(
        SharedString::from(format!("apply-{}", scheme.name)),
        tr("Apply"),
        false,
        ui,
    )
    .on_click(move |_, _, cx| theme::select_scheme(&scheme, cx))
    .into_any_element()
}

/// A color without the glass's transparency: the sample is on another theme's surface.
fn opaque(color: Hsla) -> Hsla {
    Hsla { a: 1., ..color }
}

/// A window in the theme's colors: the frame, a panel and the editor with a few lines.
fn sample(theme: &Theme) -> Div {
    let ui = theme.ui;
    let line = |width: f32, height: f32, color: Hsla| {
        div()
            .flex_none()
            .h(px(height))
            .w(relative(width))
            .rounded(px(3.))
            .bg(opaque(color))
    };
    let pane = |background: Hsla, first: Hsla| {
        div()
            .h_full()
            .min_w_0()
            .p(px(9.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .rounded(px(5.))
            .bg(opaque(background))
            .child(line(1., 8., first))
            .child(line(0.8, 4., ui.text_muted))
            .child(line(0.55, 4., ui.text_muted))
    };
    div()
        .flex_1()
        .min_w_0()
        .h(px(104.))
        .px(px(6.))
        .pt(px(13.))
        .pb(px(6.))
        .flex()
        .gap(px(5.))
        .rounded(px(9.))
        .border_1()
        .border_color(ui.island_border)
        .bg(opaque(ui.frame))
        .child(pane(ui.island, ui.accent).w(relative(0.32)))
        .child(pane(ui.editor, ui.foreground).flex_1())
}

/// The tile of a plugin with themes: a window in its colors, of the appearance shown now.
pub(crate) fn theme_face(plugin: &str, size: f32, cx: &App) -> Option<Div> {
    let shown = Theme::get(cx).appearance;
    let scheme = schemes_of(plugin, cx).into_iter().next()?;
    let name = scheme
        .theme(shown)
        .or(scheme.light.as_ref())
        .or(scheme.dark.as_ref())?;
    let colors = theme::by_name(name, cx)?.ui;
    let at = |part: f32| px(size * part);
    Some(
        div()
            .relative()
            .flex_none()
            .size(px(size))
            .rounded(px(size / 4.))
            .overflow_hidden()
            .border_1()
            .border_color(Theme::ui(cx).island_border)
            .bg(opaque(colors.frame))
            .child(
                div()
                    .absolute()
                    .top(at(0.2))
                    .bottom(at(0.14))
                    .right(at(0.14))
                    .left(at(0.4))
                    .rounded(px(3.))
                    .bg(opaque(colors.editor)),
            )
            .child(
                div()
                    .absolute()
                    .left(at(0.14))
                    .top(at(0.27))
                    .size(at(0.19))
                    .rounded(px(2.))
                    .bg(opaque(colors.accent)),
            ),
    )
}

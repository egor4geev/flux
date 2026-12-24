//! The problems' item in the status bar.

use gpui::{
    AnyElement, Hsla, InteractiveElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use flux_base::components as ui;
use flux_base::i18n::trf;
use flux_base::icons::{IconName, icon};
use flux_base::theme::UiColors;

/// Errors and warnings of the project for the status bar; a click calls `toggle` (the Problems
/// panel shows or hides). Nothing found reads "0 0", in the bar's own color.
pub fn status_item(
    (errors, warnings): (usize, usize),
    keys: Option<SharedString>,
    ui: UiColors,
    toggle: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let count = |name: IconName, color: Hsla, count: usize| {
        let color = if count > 0 { color } else { ui.text_muted };
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(icon(name, color).size(px(13.)))
            .child(count.to_string())
    };
    let tooltip = trf("Errors: {0} · Warnings: {1}", &[&errors, &warnings]);
    let item = div()
        .id("diagnostics-status")
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .px_1p5()
        .h(px(20.))
        .rounded(px(ui::RADIUS_SM))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .child(count(IconName::Error, ui.error, errors))
        .child(count(IconName::Warning, ui.warning, warnings))
        .tooltip(ui::tooltip(tooltip, keys))
        .on_click(move |_, window, cx| toggle(window, cx));
    // It fades in as the first server starts (`flux_base::motion`).
    flux_base::motion::Appear::fade().apply("diagnostics-status-appear", item)
}

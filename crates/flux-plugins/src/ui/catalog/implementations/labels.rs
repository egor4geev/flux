use gpui::prelude::*;
use gpui::{AnyElement, Div, Hsla, div, px};

use crate::base::components as ui;
use crate::base::notifications::{Progress, progress_bar};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;
use crate::model::catalog::{InstallProgress, cancel};

/// A line of quiet text among the buttons.
pub(in crate::ui::catalog) fn note(text: String, color: Hsla) -> AnyElement {
    div()
        .text_size(px(theme::TEXT_SM))
        .text_color(color)
        .child(text)
        .into_any_element()
}

pub(in crate::ui::catalog) fn broken_manifest(ui: UiColors) -> Div {
    div().text_color(ui.warning).child(tr(
        "The catalog has a manifest Flux can't read for this plugin",
    ))
}

/// An install in progress: how much is downloaded, and the way to stop it.
pub(crate) fn progress_line(id: &str, progress: &InstallProgress, ui: UiColors) -> Div {
    let done = match progress.fraction() {
        Some(fraction) if !progress.installing() => Progress::Fraction(fraction),
        _ => Progress::Indeterminate,
    };
    let id = id.to_string();
    div()
        .w_full()
        .min_h(px(28.))
        .flex()
        .items_center()
        .gap(px(11.))
        .child(div().flex_1().min_w_0().child(progress_bar(done, ui)))
        .child(note(progress.label(), ui.text_muted))
        .when(!progress.installing(), |line| {
            line.child(
                ui::text_button("plugin-get-cancel", tr("Cancel"), false, ui)
                    .on_click(move |_, _, cx| cancel(&id, cx)),
            )
        })
}

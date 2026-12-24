//! The card in the place of a terminal that didn't start: why, Try Again and Configure….

use gpui::prelude::*;
use gpui::{App, ClickEvent, Div, Window, div, px};

use crate::model::start_failure::StartFailure;
use flux_base::actions::OpenSettingsSection;
use flux_base::api::SettingsSection;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// The text of the card wraps at this width.
const TEXT_WIDTH: f32 = 420.;

/// The card in the middle of the place it is given. `close` — with a ✕ in the corner: something else is under it.
pub(crate) fn failure_card(
    failure: &StartFailure,
    ui: UiColors,
    retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    close: Option<impl Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Div {
    let text = |size: f32| {
        div()
            .max_w(px(TEXT_WIDTH))
            .text_center()
            .text_size(px(size))
    };
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(16.))
        .font_family(theme::ui_font())
        .child(icon(IconName::Warning, ui.error).size(px(20.)).flex_none())
        .child(
            text(13.)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(tr("Couldn't start the shell")),
        )
        .child(
            text(12.5)
                .text_color(ui.text_muted)
                .child(failure.to_string()),
        )
        .child(
            div()
                .flex_none()
                .pt(px(6.))
                .flex()
                .gap(px(8.))
                .child(
                    ui::text_button("terminal-configure", tr("Configure…"), false, ui).on_click(
                        |_, window, cx| {
                            let settings = OpenSettingsSection(SettingsSection::Terminal);
                            window.dispatch_action(Box::new(settings), cx)
                        },
                    ),
                )
                .child(
                    ui::primary_button("terminal-retry", tr("Try Again"), true, ui).on_click(retry),
                ),
        )
        .children(close.map(|close| {
            div().absolute().top(px(4.)).right(px(8.)).child(
                ui::icon_button("terminal-failure-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), None))
                    .on_click(close),
            )
        }))
}

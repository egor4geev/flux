//! The servers' state in the window: the item of the status bar, shortened, and the strip over a
//! file whose server has stopped.

use gpui::prelude::*;
use gpui::{Action, App, Div, Entity, EntityId, Stateful, div, px};

use crate::Editor;
use crate::actions::{RestartServer, ShowServerLog};
use crate::lsp::status;
use crate::model::lsp::store::{LspStore, Tone};
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, Theme, UiColors};

/// Longer status texts are shortened with "…": the status bar shares its width with the position,
/// language, and line endings.
const STATUS_MAX_CHARS: usize = 48;

/// The least room of the strip's text beside its buttons: with less they go to the next line.
const STRIP_TEXT_MIN: f32 = 150.;

/// Status of the active document's servers (`editor`; all servers without one) for the window
/// status bar ("rust-analyzer · Indexing 40%", "Installing pyright… 40%"), if any; a click opens
/// the window's servers ([`crate::lsp::status`]).
pub fn status_item(
    store: &LspStore,
    editor: Option<EntityId>,
    ui: UiColors,
) -> Option<impl IntoElement + use<>> {
    let status = store.status(editor)?;
    let (color, icon_name) = match status.tone {
        Tone::Quiet => (ui.dim, None),
        Tone::Warning => (ui.warning, Some(IconName::Warning)),
        Tone::Error => (ui.error, Some(IconName::Error)),
    };
    let item: Stateful<Div> = div()
        .id("lsp-status")
        .flex_none()
        .flex()
        .items_center()
        .gap_1p5()
        .whitespace_nowrap()
        .text_color(color)
        .children(icon_name.map(|name| icon(name, color).size(px(13.))))
        .child(shorten(&status.text, STATUS_MAX_CHARS));
    let item = match status.tooltip {
        Some(tooltip) => item.tooltip(ui::tooltip(tooltip, None)),
        None => item.tooltip(ui::tooltip(tr("Language Servers"), None)),
    };
    // It fades in as it comes (`flux_base::motion`).
    Some(
        flux_base::motion::Appear::fade().apply(
            "lsp-status-appear",
            div()
                .flex_none()
                .child(status::clickable_status(item, &store.status_ui, ui)),
        ),
    )
}

/// Over the text of a file whose main server has stopped: what doesn't work without it, the way
/// back, and the log.
pub fn stopped_strip(
    store: &LspStore,
    editor: &Entity<Editor>,
    cx: &App,
) -> Option<impl IntoElement + use<>> {
    let (key, has_log) = store.stopped_server(editor, cx)?;
    let ui = Theme::ui(cx);
    let text = trf(
        "{0} has stopped. Hints and navigation don’t work for now.",
        &[&key.name()],
    );
    let log = has_log.then(|| {
        let action = Box::new(ShowServerLog(key.clone()));
        strip_button("stopped-server-log", tr("Show Log"), action, ui)
    });
    let restart = Box::new(RestartServer(key));
    Some(
        div()
            .flex_none()
            .min_h(px(34.))
            .px_3()
            .py(px(3.))
            .flex()
            // In a narrow area the buttons go under the text.
            .flex_wrap()
            .items_center()
            .gap_x(px(9.))
            .bg(UiColors::tint(ui.error, 0.07))
            .border_b_1()
            .border_color(ui.divider)
            .text_size(px(theme::TEXT_SM))
            .child(icon(IconName::Error, ui.error).size(px(15.)).flex_none())
            .child(
                div()
                    .flex_1()
                    .min_w(px(STRIP_TEXT_MIN))
                    .truncate()
                    .child(text),
            )
            .child(strip_button(
                "stopped-server-restart",
                tr("Restart"),
                restart,
                ui,
            ))
            .children(log),
    )
}

/// A button of [`stopped_strip`]: an accent label, a backdrop under the mouse.
fn strip_button(
    id: &'static str,
    label: &'static str,
    action: Box<dyn Action>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(26.))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(ui::RADIUS_SM))
        .text_color(ui.accent_text)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(move |style| style.bg(ui.pressed))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
        .child(label)
}

/// `text` cut to `max` characters with "…".
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut short: String = text.chars().take(max.saturating_sub(1)).collect();
    short.push('…');
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_status_is_shortened() {
        assert_eq!(shorten("rust-analyzer", 20), "rust-analyzer");
        assert_eq!(shorten("abcdef", 4), "abc…");
    }
}

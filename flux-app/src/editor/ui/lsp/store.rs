//! The servers' state in the status bar: the item, shortened.

use gpui::{
    Div, EntityId, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::UiColors;
use crate::editor::lsp::status;
use crate::editor::model::lsp::store::{LspStore, Tone};
use crate::i18n::tr;

/// Longer status texts are shortened with "…": the status bar shares its width with the position,
/// language, and line endings.
const STATUS_MAX_CHARS: usize = 48;

/// Status of the active document's servers (`editor`; all servers without one) for the window
/// status bar ("rust-analyzer · Indexing 40%", "Installing pyright… 40%"), if any; a click opens
/// the window's servers ([`crate::editor::lsp::status`]).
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
    // It fades in as it comes (`crate::base::motion`).
    Some(
        crate::base::motion::Appear::fade().apply(
            "lsp-status-appear",
            div()
                .flex_none()
                .child(status::clickable_status(item, &store.status_ui, ui)),
        ),
    )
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

//! A row of the menu: what kind of item it is, its label, what it is of.

use flux_lsp::lsp_types::CompletionItemKind;
use gpui::prelude::*;
use gpui::{Div, FontWeight, HighlightStyle, Hsla, Stateful, StyledText, div, px};

use crate::model::completion::{Item, Match};
use crate::ui::popup;
use flux_base::picker::byte_ranges;
use flux_base::theme::{self, UiColors};

/// The kind's letter before the label, and the gap after it.
pub(in crate::ui::completion) const KIND_SIZE: f32 = 16.;

pub(in crate::ui::completion) const KIND_GAP: f32 = 8.;

/// A row: the kind's letter, the label with the matched characters, its detail and description.
pub(in crate::ui::completion) fn row(
    item: &Item,
    m: &Match,
    index: usize,
    selected: bool,
    ui: UiColors,
) -> Stateful<Div> {
    let (letter, color) = kind_style(item.lsp.kind, ui);
    let deprecated = item.deprecated();
    let inline_detail = item
        .lsp
        .label_details
        .as_ref()
        .and_then(|d| d.detail.clone());
    let description = item.description();
    let label = label_text(&item.lsp.label, &m.positions, ui);
    popup::row(index, selected, ui)
        .font_family(theme::code_font())
        .child(kind_letter(letter, color))
        .child(
            div()
                .flex_none()
                .flex()
                .items_baseline()
                .text_color(if deprecated { ui.dim } else { ui.foreground })
                .when(deprecated, |label| label.line_through())
                .child(label)
                .children(inline_detail.map(|detail| div().text_color(ui.dim).child(detail))),
        )
        // Right-aligned; a description too long is cut at its end, not at its start.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .overflow_hidden()
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .children(
                    description
                        .map(|text| div().ml_auto().flex_none().whitespace_nowrap().child(text)),
                ),
        )
}

/// The label with the matched characters highlighted.
fn label_text(label: &str, positions: &[usize], ui: UiColors) -> StyledText {
    let style = HighlightStyle {
        color: Some(ui.match_text),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    StyledText::new(label.to_string()).with_highlights(
        byte_ranges(label, positions)
            .into_iter()
            .map(|r| (r, style)),
    )
}

/// The kind of an item as a letter: its hue groups kinds (functions violet, types orange, values
/// blue, keywords red).
fn kind_letter(letter: &'static str, color: Hsla) -> Div {
    div()
        .flex_none()
        .w(px(KIND_SIZE))
        .flex()
        .justify_center()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(letter)
}

fn kind_style(kind: Option<CompletionItemKind>, ui: UiColors) -> (&'static str, Hsla) {
    use CompletionItemKind as Kind;
    match kind {
        Some(Kind::METHOD) => ("m", ui.violet),
        Some(Kind::FUNCTION) => ("f", ui.violet),
        Some(Kind::CONSTRUCTOR) => ("c", ui.violet),
        Some(Kind::FIELD) => ("f", ui.blue),
        Some(Kind::PROPERTY) => ("p", ui.blue),
        Some(Kind::VARIABLE) => ("v", ui.cyan),
        Some(Kind::VALUE) => ("v", ui.blue),
        Some(Kind::CONSTANT) => ("c", ui.blue),
        Some(Kind::ENUM_MEMBER) => ("e", ui.blue),
        Some(Kind::CLASS) => ("C", ui.orange),
        Some(Kind::STRUCT) => ("S", ui.orange),
        Some(Kind::ENUM) => ("E", ui.orange),
        Some(Kind::TYPE_PARAMETER) => ("T", ui.orange),
        Some(Kind::INTERFACE) => ("I", ui.teal),
        Some(Kind::MODULE) => ("M", ui.amber),
        Some(Kind::EVENT) => ("e", ui.amber),
        Some(Kind::KEYWORD) => ("k", ui.red),
        Some(Kind::OPERATOR) => ("o", ui.red),
        Some(Kind::SNIPPET) => ("s", ui.green),
        Some(Kind::COLOR) => ("c", ui.pink),
        Some(Kind::FOLDER) => ("D", ui.folder),
        Some(Kind::FILE | Kind::REFERENCE | Kind::UNIT) => ("r", ui.dim),
        _ => ("t", ui.dim),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::theme::Theme;

    #[test]
    fn kinds_have_letters_and_colors() {
        let ui = Theme::flux_night().ui;
        assert_eq!(
            kind_style(Some(CompletionItemKind::METHOD), ui),
            ("m", ui.violet)
        );
        assert_eq!(
            kind_style(Some(CompletionItemKind::STRUCT), ui),
            ("S", ui.orange)
        );
        assert_eq!(kind_style(None, ui), ("t", ui.dim));
    }
}

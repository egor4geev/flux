use flux_plugin::api::ui::{Span, Tone};
use gpui::{FontWeight, StyledText, TextRun, font};

use crate::base::theme::{self, UiColors};
use crate::model::view::single_line;

pub(crate) fn tone_color(tone: Tone, ui: UiColors) -> gpui::Hsla {
    match tone {
        Tone::Normal => ui.foreground,
        Tone::Muted => ui.text_muted,
        Tone::Dim => ui.dim,
        Tone::Accent => ui.accent_text,
        Tone::Success => ui.success,
        Tone::Warning => ui.warning,
        Tone::Error => ui.error,
    }
}

/// Spans as one styled text. Highlighted spans get the background of search matches (the current
/// match's in a selected row); `one_line` turns line breaks into spaces (a row, a tree label).
pub(in crate::ui::view) fn styled(
    spans: &[Span],
    ui: UiColors,
    selected: bool,
    one_line: bool,
) -> StyledText {
    let mut text = String::new();
    let mut runs = Vec::with_capacity(spans.len());
    for span in spans.iter().filter(|span| !span.text.is_empty()) {
        let mut run_font = font(if span.code {
            theme::code_font()
        } else {
            theme::ui_font()
        });
        if span.bold {
            run_font.weight = FontWeight::SEMIBOLD;
        }
        let piece = if one_line {
            single_line(&span.text)
        } else {
            span.text.clone()
        };
        runs.push(TextRun {
            len: piece.len(),
            font: run_font,
            color: tone_color(span.tone, ui),
            background_color: span.highlight.then_some(if selected {
                ui.search_match_active
            } else {
                ui.search_match
            }),
            underline: None,
            strikethrough: None,
        });
        text.push_str(&piece);
    }
    StyledText::new(text).with_runs(runs)
}

/// The same text, bold: a file over its places, the name of a chat.
pub(in crate::ui::view) fn bold(spans: &[Span]) -> Vec<Span> {
    spans
        .iter()
        .cloned()
        .map(|span| Span { bold: true, ..span })
        .collect()
}

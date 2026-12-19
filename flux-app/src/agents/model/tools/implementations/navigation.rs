use std::fmt::Write as _;
use std::path::Path;

use flux_core::Rope;
use flux_lsp::lsp_types::{HoverContents, MarkedString};

use crate::agents::model::tools::{MAX_CODE_CHARS, Query, cut, shown};
use crate::editor::locations::NavTarget;

/// The word under a position (the symbol's name for the answer).
pub(in crate::agents) fn word_at(text: &Rope, pos: usize) -> Option<String> {
    crate::editor::navigation::word_at(text, pos).map(|range| text.slice(range).to_string())
}

/// Builds the heading on the calling thread before the background lookup.
pub(in crate::agents) fn places_heading(query: Query, name: &str, targets: &[NavTarget]) -> String {
    match query {
        Query::Definition if targets.len() == 1 => format!("The definition of `{name}`:"),
        Query::Definition => format!("{} definitions of `{name}`:", targets.len()),
        _ if targets.len() == 1 => format!("1 usage of `{name}`:"),
        _ => format!("{} usages of `{name}`:", targets.len()),
    }
}

/// Orders the targets in the background before reading their files.
pub(in crate::agents) fn sorted_places(targets: &[NavTarget]) -> Vec<&NavTarget> {
    let mut sorted: Vec<&NavTarget> = targets.iter().collect();
    sorted.sort_by(|a, b| {
        a.path
            .cmp(&b.path)
            .then_with(|| a.range.start.line.cmp(&b.range.start.line))
            .then_with(|| a.range.start.character.cmp(&b.range.start.character))
    });
    sorted
}

/// Appends a location and its code in the background lookup.
pub(in crate::agents) fn write_place(
    out: &mut String,
    target: &NavTarget,
    text: Option<Rope>,
    root: Option<&Path>,
) {
    let line = target.range.start.line as usize;
    let code = text
        .filter(|text| line < text.len_lines())
        .map(|text| {
            let content: String = text
                .line(line)
                .chars()
                .take_while(|c| *c != '\n' && *c != '\r')
                .collect();
            cut(content.trim(), MAX_CODE_CHARS)
        })
        .unwrap_or_default();
    let _ = writeln!(
        out,
        "{}:{}:{}  {code}",
        shown(&target.path, root),
        line + 1,
        target.range.start.character + 1
    );
}

/// Hover contents as Markdown for the model.
pub(in crate::agents) fn hover_text(contents: HoverContents) -> Option<String> {
    let marked = |marked: MarkedString| match marked {
        MarkedString::String(text) => text,
        MarkedString::LanguageString(code) => {
            format!("```{}\n{}\n```", code.language, code.value)
        }
    };
    let text = match contents {
        HoverContents::Scalar(scalar) => marked(scalar),
        HoverContents::Array(items) => items
            .into_iter()
            .map(marked)
            .collect::<Vec<_>>()
            .join("\n\n"),
        HoverContents::Markup(markup) => markup.value,
    };
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types;

    #[test]
    fn hover_becomes_markdown() {
        let contents = HoverContents::Array(vec![
            MarkedString::LanguageString(lsp_types::LanguageString {
                language: "rust".into(),
                value: "pub fn total() -> u32".into(),
            }),
            MarkedString::String("Sums the items.".into()),
        ]);
        assert_eq!(
            hover_text(contents).unwrap(),
            "```rust\npub fn total() -> u32\n```\n\nSums the items."
        );
        assert_eq!(
            hover_text(HoverContents::Scalar(MarkedString::String(" ".into()))),
            None
        );
    }
}

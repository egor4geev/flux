//! Hover targets in the document and the combined documentation from the language servers.

use std::ops::Range;

use flux_core::text::{CharClass, char_class, line_len, line_start};
use flux_core::{Rope, movement};
use flux_lsp::lsp_types::{HoverContents, MarkedString};
use gpui::EntityId;

use crate::base::links;
use crate::base::markdown::{self, Block, CodeBlock};
use crate::editor::model::diagnostics::Diagnostics;

/// Finds the plugin link at a document character on the editor thread.
pub(in crate::editor) fn link_in_document(
    text: &Rope,
    pos: usize,
    store: Option<EntityId>,
) -> Option<(Range<usize>, links::Link)> {
    const MAX_LINE: usize = 2000;
    if pos >= text.len_chars() {
        return None;
    }
    let line = text.char_to_line(pos);
    let start = line_start(text, line);
    let len = line_len(text, line);
    if len > MAX_LINE {
        return None;
    }
    let line_text = text.slice(start..start + len).to_string();
    let byte = line_text
        .char_indices()
        .nth(pos - start)
        .map_or(line_text.len(), |(byte, _)| byte);
    let link = links::find(store, &line_text)
        .into_iter()
        .find(|link| link.range.contains(&byte))?;
    let from = start + line_text[..link.range.start].chars().count();
    let to = from + link.text.chars().count();
    Some((from..to, link))
}

/// The servers' hovers so far, joined in their order ([`flux_lsp::merge::hovers`]): blocks and the
/// range of the symbol.
pub(in crate::editor) async fn prepare(
    answers: &[(usize, Option<flux_lsp::lsp_types::Hover>)],
    text: &flux_core::Rope,
    language: Option<std::sync::Arc<flux_syntax::Language>>,
    scopes: Vec<String>,
    cx: &mut gpui::AsyncApp,
) -> (Vec<Block>, Option<Range<usize>>) {
    let mut ordered: Vec<_> = answers.to_vec();
    ordered.sort_by_key(|(index, _)| *index);
    let hover =
        flux_lsp::merge::hovers(ordered.into_iter().filter_map(|(_, hover)| hover).collect());
    let range = hover
        .as_ref()
        .and_then(|hover| hover.range)
        .map(|range| flux_lsp::position::range_from_lsp(text, range));
    let blocks = match hover {
        Some(hover) => {
            cx.background_executor()
                .spawn(async move {
                    let mut blocks = hover_blocks(hover.contents);
                    markdown::highlight(&mut blocks, language, &scopes);
                    blocks
                })
                .await
        }
        None => Vec::new(),
    };
    (blocks, range)
}

fn hover_blocks(contents: HoverContents) -> Vec<Block> {
    let mut blocks = match contents {
        HoverContents::Scalar(marked) => marked_blocks(marked),
        HoverContents::Array(items) => {
            let mut blocks = Vec::new();
            for marked in items {
                blocks.push(Block::Rule);
                blocks.extend(marked_blocks(marked));
            }
            blocks
        }
        HoverContents::Markup(content) => markdown::markup(&content),
    };
    markdown::tidy(&mut blocks);
    blocks
}

fn marked_blocks(marked: MarkedString) -> Vec<Block> {
    match marked {
        MarkedString::String(text) => markdown::parse(&text),
        MarkedString::LanguageString(code) => vec![Block::Code(CodeBlock {
            language: Some(code.language.to_ascii_lowercase()),
            text: code.value.trim_end_matches('\n').to_string(),
            highlights: Vec::new(),
        })],
    }
}

/// What a pause of the mouse at `pos` is about: a plugin's link with a tooltip (all of it), else
/// the symbol there.
pub(in crate::editor) fn hover_range(
    text: &Rope,
    diagnostics: &Diagnostics,
    plugin_link: Option<(Range<usize>, links::Link)>,
    pos: usize,
) -> Option<Range<usize>> {
    match plugin_link {
        Some((range, link)) if link.tooltip => Some(range),
        _ => symbol_range(text, diagnostics, pos),
    }
}

/// The symbol at `pos`: its word, or the character itself if a diagnostic is there.
fn symbol_range(text: &Rope, diagnostics: &Diagnostics, pos: usize) -> Option<Range<usize>> {
    word_at(text, pos).or_else(|| (!diagnostics.at(pos).is_empty()).then_some(pos..pos + 1))
}

pub(in crate::editor) fn word_at(text: &Rope, pos: usize) -> Option<Range<usize>> {
    (char_class(text.char(pos)) == CharClass::Word).then(|| {
        let word = movement::word_range_at(text, pos);
        word.from()..word.to()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_lsp::lsp_types::{LanguageString, MarkupContent, MarkupKind};

    #[test]
    fn hover_range_uses_character_offsets_and_skips_plain_punctuation() {
        let text = Rope::from_str("é 猫abc!");
        let diagnostics = Diagnostics::default();
        assert_eq!(hover_range(&text, &diagnostics, None, 4), Some(2..6));
        assert_eq!(hover_range(&text, &diagnostics, None, 6), None);
    }

    #[test]
    fn plugin_links_skip_document_end_and_long_lines() {
        let text = Rope::from_str(&"é".repeat(2001));
        assert!(link_in_document(&text, 2001, None).is_none());
        assert!(link_in_document(&text, 2000, None).is_none());
    }

    #[test]
    fn hover_contents_of_every_shape_become_blocks() {
        let markup = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: "```rust\nfn len(&self) -> usize\n```\n\n---\n\nReturns the length.".into(),
        });
        let blocks = hover_blocks(markup);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(matches!(&blocks[0], Block::Code(code) if code.text == "fn len(&self) -> usize"));
        assert_eq!(blocks[1], Block::Rule);

        // Old-style marked strings: a code block and Markdown, separated; no leading rule.
        let array = HoverContents::Array(vec![
            MarkedString::LanguageString(LanguageString {
                language: "Go".into(),
                value: "func Println(a ...any)\n".into(),
            }),
            MarkedString::String("Println formats.".into()),
        ]);
        let blocks = hover_blocks(array);
        assert_eq!(blocks.len(), 3, "{blocks:#?}");
        assert!(
            matches!(&blocks[0], Block::Code(code) if code.language.as_deref() == Some("go")
                && code.text == "func Println(a ...any)")
        );
        assert_eq!(blocks[1], Block::Rule);

        let plain = HoverContents::Markup(MarkupContent {
            kind: MarkupKind::PlainText,
            value: "x: *int".into(),
        });
        assert!(
            matches!(&hover_blocks(plain)[0], Block::Paragraph(spans) if spans[0].text == "x: *int")
        );
        let empty = HoverContents::Scalar(MarkedString::String("  \n".into()));
        assert!(hover_blocks(empty).is_empty());
    }
}

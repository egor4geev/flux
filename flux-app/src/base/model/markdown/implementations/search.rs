//! Searchable texts and their matches.

use std::ops::Range;

use crate::base::model::markdown::{Block, Span};

/// The texts the blocks draw, in the order they are drawn (tables row by row, code blocks as their
/// lines): what a search counts its matches in, so `Marks` mark the same ones.
pub fn block_texts(blocks: &[Block]) -> Vec<String> {
    let spans_text = |spans: &[Span]| {
        spans
            .iter()
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    let mut texts = Vec::new();
    for block in blocks {
        match block {
            Block::Paragraph(spans) | Block::Heading(spans) | Block::Quote(spans) => {
                texts.push(spans_text(spans))
            }
            Block::Item { spans, .. } => texts.push(spans_text(spans)),
            Block::Code(code) => texts.push(code.text.clone()),
            Block::Table(table) => {
                for row in std::iter::once(&table.header).chain(&table.rows) {
                    texts.extend(row.iter().map(|cell| spans_text(cell)));
                }
            }
            Block::Rule => {}
        }
    }
    texts
}

/// Where `needle` (lowercase chars) occurs in `text`, case-insensitively, without overlaps: byte
/// ranges of `text`.
pub fn occurrences(text: &str, needle: &[char]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let mut index = 0;
    while index + needle.len() <= chars.len() {
        if needle
            .iter()
            .enumerate()
            .all(|(offset, &n)| same(chars[index + offset].1, n))
        {
            let start = chars[index].0;
            let end = chars
                .get(index + needle.len())
                .map_or(text.len(), |(byte, _)| *byte);
            found.push(start..end);
            index += needle.len();
        } else {
            index += 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::markdown::parse;

    #[test]
    fn search_follows_block_order_and_counts_utf8_bytes() {
        let texts = block_texts(&parse("# Тест\n\n| A | B |\n|---|---|\n| **Яя**я | 2 |"));
        assert_eq!(texts, ["Тест", "A", "B", "Яяя", "2"]);
        assert_eq!(
            occurrences(&texts[3], &['я', 'я']),
            std::iter::once(0..4).collect::<Vec<_>>()
        );
        assert!(occurrences(&texts[3], &[]).is_empty());
    }
}

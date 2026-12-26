//! Searchable texts and their matches.

use std::ops::Range;

use crate::model::markdown::{Block, Needle, Span};

/// The texts the blocks draw, in the order they are drawn (tables row by row, code blocks as their
/// lines, without what is hidden): what a search counts its matches in, so `Marks` mark the same ones.
pub fn block_texts(blocks: &[Block]) -> Vec<String> {
    let spans_text = |spans: &[Span]| {
        spans
            .iter()
            .filter(|span| !span.style.hidden)
            .map(|span| span.text.as_str())
            .collect::<String>()
    };
    let mut texts = Vec::new();
    for block in blocks {
        collect_block_texts(block, &spans_text, &mut texts);
    }
    texts
}

fn collect_block_texts(
    block: &Block,
    spans_text: &impl Fn(&[Span]) -> String,
    texts: &mut Vec<String>,
) {
    match block {
        Block::Paragraph(spans) | Block::Heading { spans, .. } | Block::Quote(spans) => {
            texts.push(spans_text(spans))
        }
        Block::Item { spans, .. } => texts.push(spans_text(spans)),
        Block::Callout { title, blocks, .. } => {
            if !title.is_empty() {
                texts.push(spans_text(title));
            }
            for inner in blocks {
                collect_block_texts(inner, spans_text, texts);
            }
        }
        Block::Code(code) => texts.push(code.text.clone()),
        Block::Table(table) => {
            for row in std::iter::once(&table.header).chain(&table.rows) {
                texts.extend(row.iter().map(|cell| spans_text(cell)));
            }
        }
        Block::Rule => {}
    }
}

/// Where `needle` occurs in `text`, without overlaps: byte ranges of `text`.
pub fn occurrences(text: &str, needle: &Needle) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    if needle.is_empty() {
        return found;
    }
    let mut at = 0;
    while let Some(first) = text[at..].chars().next() {
        match match_length(&text[at..], needle) {
            Some(length) => {
                found.push(at..at + length);
                at += length;
            }
            None => at += first.len_utf8(),
        }
    }
    found
}

/// How many bytes of `text` the needle takes, when `text` starts with it.
fn match_length(text: &str, needle: &Needle) -> Option<usize> {
    let mut chars = text.chars();
    let mut length = 0;
    for &wanted in &needle.chars {
        let char = chars.next().filter(|&char| needle.same(char, wanted))?;
        length += char.len_utf8();
    }
    Some(length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::markdown::parse;

    #[test]
    fn search_follows_block_order_and_counts_utf8_bytes() {
        let texts = block_texts(&parse("# Тест\n\n| A | B |\n|---|---|\n| **Яя**я | 2 |"));
        assert_eq!(texts, ["Тест", "A", "B", "Яяя", "2"]);
        assert_eq!(
            occurrences(&texts[3], &Needle::new("яЯ", false)),
            std::iter::once(0..4).collect::<Vec<_>>()
        );
        assert!(occurrences(&texts[3], &Needle::default()).is_empty());
    }

    #[test]
    fn the_case_matters_when_asked() {
        let found = |query, case| occurrences("Config config CONFIG", &Needle::new(query, case));
        assert_eq!(found("Config", false).len(), 3);
        assert_eq!(
            found("Config", true),
            std::iter::once(0..6).collect::<Vec<_>>()
        );
        assert!(found("cONFIG", true).is_empty());
        assert_eq!(occurrences("aaa", &Needle::new("aa", false)).len(), 1);
    }

    #[test]
    fn search_covers_callouts_tasks_colors_markers_and_strike() {
        let md = concat!(
            "## :blue[Заголовок]\n\n",
            "- [x] :green[готово]\n",
            "- [ ] ~~старое~~ ==новое==\n\n",
            "> [!warning] Важно\n",
            "> Проверь :orange[контраст].\n",
        );
        let texts = block_texts(&parse(md));
        assert_eq!(
            texts,
            [
                "Заголовок",
                "готово",
                "старое новое",
                "Важно",
                "Проверь контраст."
            ]
        );
        assert_eq!(
            occurrences(&texts[4], &Needle::new("контраст", false)).len(),
            1
        );
    }
}

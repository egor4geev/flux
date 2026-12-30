//! The part of an answer's blocks typed out so far. The Markdown is parsed whole and cut here, so
//! its markup never shows and never changes under the reader.

use flux_base::markdown::{Block, Span, block_texts};

use crate::model::transcript::TypedPoint;

/// All the text of a block: what a [`TypedPoint`] counts its bytes in.
pub(crate) fn block_text(block: &Block) -> String {
    match block {
        Block::Code(code) => code.text.clone(),
        _ => block_texts(std::slice::from_ref(block)).concat(),
    }
}

/// The point after the last letter.
pub(crate) fn typed_end(blocks: &[Block]) -> TypedPoint {
    match blocks.last() {
        Some(last) => TypedPoint {
            block: blocks.len() - 1,
            byte: block_text(last).len(),
        },
        None => TypedPoint::default(),
    }
}

/// How many characters `blocks` hold, then how many blocks: what of an answer is there already.
/// Characters rather than bytes: raw markup takes one byte a character, Cyrillic two.
pub(crate) fn blocks_extent(blocks: &[Block]) -> (usize, usize) {
    let letters = blocks.iter().map(|block| block_text(block).chars().count());
    (letters.sum(), blocks.len())
}

/// How many characters of `blocks` are before `point`.
pub(crate) fn typed_letters(blocks: &[Block], point: TypedPoint) -> usize {
    let whole = &blocks[..point.block.min(blocks.len())];
    let last = blocks.get(point.block).map_or(0, |block| {
        let text = block_text(block);
        text.get(..point.byte).unwrap_or(&text).chars().count()
    });
    blocks_extent(whole).0 + last
}

/// The point `letters` characters into `blocks`, or their end.
pub(crate) fn point_at_letters(blocks: &[Block], letters: usize) -> TypedPoint {
    let mut left = letters;
    for (block, item) in blocks.iter().enumerate() {
        let text = block_text(item);
        if let Some((byte, _)) = text.char_indices().nth(left) {
            return TypedPoint { block, byte };
        }
        left -= text.chars().count();
    }
    typed_end(blocks)
}

/// The blocks up to `point`. The rest of the word there keeps its room without being drawn, and so
/// does the rest of a table's row: nothing typed moves once it is there.
#[cfg(test)]
pub(crate) fn typed_blocks(blocks: &[Block], point: TypedPoint) -> Vec<Block> {
    let mut shown = Vec::new();
    type_on(&mut shown, blocks, TypedPoint::default(), point);
    shown
}

/// Brings `shown`, the blocks up to `from`, up to `to`: only the blocks between are copied.
pub(crate) fn type_on(shown: &mut Vec<Block>, blocks: &[Block], from: TypedPoint, to: TypedPoint) {
    let start = from.block.min(to.block).min(shown.len());
    shown.truncate(start);
    let whole = to.block.min(blocks.len());
    shown.extend_from_slice(&blocks[start..whole.max(start)]);
    let tail = blocks
        .get(to.block)
        .and_then(|block| typed_block(block, to.byte));
    shown.extend(tail);
}

/// `block` up to `byte` of its text; `None` while nothing of it is typed.
fn typed_block(block: &Block, byte: usize) -> Option<Block> {
    if byte == 0 {
        // A rule has no text: it is there as the point comes to it.
        return matches!(block, Block::Rule).then(|| block.clone());
    }
    let mut block = block.clone();
    match &mut block {
        Block::Paragraph(spans) | Block::Heading { spans, .. } | Block::Quote(spans) => {
            cut_spans(spans, byte)
        }
        Block::Item { spans, .. } => cut_spans(spans, byte),
        Block::Callout { title, blocks, .. } => {
            let mut left = byte;
            if !title.is_empty() {
                let title_len: usize = title.iter().map(|span| span.text.len()).sum();
                if left < title_len {
                    cut_spans(title, left);
                    blocks.clear();
                    return Some(block);
                }
                left -= title_len;
            }
            let mut kept = Vec::new();
            for inner in blocks.iter() {
                if left == 0 {
                    break;
                }
                let len = block_text(inner).len();
                if left < len {
                    if let Some(cut) = typed_block(inner, left) {
                        kept.push(cut);
                    }
                    break;
                }
                kept.push(inner.clone());
                left -= len;
            }
            *blocks = kept;
        }
        Block::Code(code) => {
            code.text.truncate(byte);
            let last = code.text.matches('\n').count();
            code.highlights.truncate(last + 1);
            let line = code.text.rsplit('\n').next().unwrap_or_default();
            let letters = line.chars().count();
            if let Some(spans) = code.highlights.get_mut(last) {
                spans.retain(|span| span.start < letters);
                for span in spans {
                    span.end = span.end.min(letters);
                }
            }
        }
        Block::Table(table) => {
            let mut left = byte;
            let mut rows = 0;
            for row in std::iter::once(&mut table.header).chain(&mut table.rows) {
                if left == 0 {
                    break;
                }
                rows += 1;
                for cell in row {
                    let length: usize = cell.iter().map(|span| span.text.len()).sum();
                    if left < length {
                        cut_cell(cell, left);
                    }
                    left = left.saturating_sub(length);
                }
            }
            table.rows.truncate(rows - 1);
        }
        Block::Rule => {}
    }
    Some(block)
}

/// `spans` up to `byte`, then the rest of the word there, hidden.
fn cut_spans(spans: &mut Vec<Span>, byte: usize) {
    let rest = hide_after(spans, byte);
    let mut word = true;
    let mut end = rest;
    for span in &mut spans[rest..] {
        if !word {
            break;
        }
        if let Some(space) = span.text.find(char::is_whitespace) {
            span.text.truncate(space);
            word = false;
        }
        end += 1;
    }
    spans.truncate(end);
    spans.retain(|span| !span.text.is_empty());
}

/// `spans` up to `byte`, all the rest of them hidden.
fn cut_cell(spans: &mut Vec<Span>, byte: usize) {
    hide_after(spans, byte);
}

/// Hides what is after `byte`, splitting the span there; the index of the first hidden span.
fn hide_after(spans: &mut Vec<Span>, byte: usize) -> usize {
    let mut left = byte;
    let mut index = 0;
    while index < spans.len() && spans[index].text.len() <= left {
        left -= spans[index].text.len();
        index += 1;
    }
    if index < spans.len() && left > 0 {
        let mut rest = spans[index].clone();
        rest.text = spans[index].text.split_off(left);
        index += 1;
        spans.insert(index, rest);
    }
    for span in &mut spans[index..] {
        span.style.hidden = true;
    }
    index
}

/// Where the last letter typed is among the drawn texts of `shown`: the text's index, and how many
/// hidden bytes follow in it. `None` before the first letter.
pub(crate) fn typed_place(shown: &[Block]) -> Option<(usize, usize)> {
    let before = shown
        .iter()
        .map(block_text_count)
        .sum::<usize>()
        .checked_sub(1)?;
    block_tail_place(shown.last()?, before)
}

fn block_text_count(block: &Block) -> usize {
    match block {
        Block::Rule => 0,
        Block::Table(table) => table.header.len() + table.rows.iter().map(Vec::len).sum::<usize>(),
        Block::Callout { title, blocks, .. } => {
            usize::from(!title.is_empty()) + blocks.iter().map(block_text_count).sum::<usize>()
        }
        _ => 1,
    }
}

fn hidden_bytes(spans: &[Span]) -> usize {
    spans
        .iter()
        .filter(|span| span.style.hidden)
        .map(|span| span.text.len())
        .sum()
}

fn block_tail_place(block: &Block, before: usize) -> Option<(usize, usize)> {
    Some(match block {
        Block::Paragraph(spans) | Block::Heading { spans, .. } | Block::Quote(spans) => {
            (before, hidden_bytes(spans))
        }
        Block::Item { spans, .. } => (before, hidden_bytes(spans)),
        Block::Callout { title, blocks, .. } => match blocks.last() {
            Some(last) => block_tail_place(last, before)?,
            None => (before, hidden_bytes(title)),
        },
        Block::Table(table) => {
            // The last cell with a letter in sight.
            let cells: Vec<&Vec<Span>> = std::iter::once(&table.header)
                .chain(&table.rows)
                .flatten()
                .collect();
            let after = cells
                .iter()
                .rev()
                .take_while(|cell| cell.iter().all(|span| span.style.hidden))
                .count();
            let cell = cells.len().checked_sub(after + 1)?;
            (before - after, hidden_bytes(cells[cell]))
        }
        Block::Code(_) | Block::Rule => (before, 0),
    })
}

/// What the reader sees of `blocks`, a line per text.
#[cfg(test)]
pub(crate) fn shown_text(blocks: &[Block]) -> String {
    let texts = block_texts(blocks);
    texts.join("\n").trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::markdown::parse;

    fn at(source: &str, block: usize, byte: usize) -> Vec<Block> {
        typed_blocks(&parse(source), TypedPoint { block, byte })
    }

    fn drawn(spans: &[Span]) -> (String, String) {
        let part = |hidden: bool| {
            spans
                .iter()
                .filter(|span| span.style.hidden == hidden)
                .map(|span| span.text.as_str())
                .collect()
        };
        (part(false), part(true))
    }

    #[test]
    fn the_rest_of_the_word_keeps_its_room() {
        let shown = at("one **two**three four", 0, 5);
        let Block::Paragraph(spans) = &shown[0] else {
            panic!("{shown:?}");
        };
        assert_eq!(drawn(spans), ("one t".into(), "wothree".into()));
        assert_eq!(typed_place(&shown), Some((0, 7)));
        // Between two words nothing is hidden, and a search sees only what is drawn.
        let shown = at("one two", 0, 3);
        assert_eq!(typed_place(&shown), Some((0, 0)));
        assert_eq!(shown_text(&at("one two", 0, 5)), "one t");
    }

    #[test]
    fn a_table_comes_row_by_row() {
        let table = "| ab | cd |\n|---|---|\n| ef | gh |\n| ij | kl |";
        let shown = at(table, 0, 5);
        let Block::Table(cut) = &shown[0] else {
            panic!("{shown:?}");
        };
        assert_eq!(cut.rows.len(), 1);
        assert_eq!(drawn(&cut.rows[0][0]), ("e".into(), "f".into()));
        assert_eq!(drawn(&cut.rows[0][1]), (String::new(), "gh".into()));
        assert_eq!(typed_place(&shown), Some((2, 1)));
    }

    #[test]
    fn code_is_cut_with_its_colors() {
        use flux_syntax::{Highlight, HighlightSpan};
        let mut blocks = parse("```rust\nlet a;\nlet bcd;\n```");
        let span = |start, end| HighlightSpan {
            start,
            end,
            highlight: Highlight(0),
        };
        if let Block::Code(code) = &mut blocks[0] {
            code.highlights = vec![vec![span(0, 3)], vec![span(0, 3), span(4, 7), span(7, 8)]];
        }
        let shown = typed_blocks(&blocks, TypedPoint { block: 0, byte: 12 });
        let Block::Code(code) = &shown[0] else {
            panic!("{shown:?}");
        };
        assert_eq!(code.text, "let a;\nlet b");
        assert_eq!(code.highlights[1], [span(0, 3), span(4, 5)]);
    }

    #[test]
    fn typing_on_copies_the_tail_only() {
        let blocks = parse("# One\n\ntwo\n\n---\n\n- three\n- four");
        let mut shown = Vec::new();
        let mut from = TypedPoint::default();
        for block in 0..blocks.len() {
            for byte in 0..=block_text(&blocks[block]).len() {
                let to = TypedPoint { block, byte };
                type_on(&mut shown, &blocks, from, to);
                assert_eq!(shown, typed_blocks(&blocks, to));
                from = to;
            }
        }
        assert_eq!(shown, blocks);
        assert_eq!(from, typed_end(&blocks));
    }

    #[test]
    fn typing_on_handles_headings_tasks_callouts_colors_and_marker() {
        let sample = concat!(
            "# Что умеет разметка\n\n",
            "Текст ~~зачёркнут~~, :green[зелёный] и ==маркер==.\n\n",
            "- [x] сделано\n",
            "- [ ] осталось\n\n",
            "> [!note] Выноски\n",
            "> Пять видов.\n",
            ">\n",
            "> - [x] внутри\n\n",
            "> [!tip]\n",
            "> Без заголовка.\n",
        );
        let blocks = parse(sample);
        let mut shown = Vec::new();
        let mut from = TypedPoint::default();
        for block in 0..blocks.len() {
            let text = block_text(&blocks[block]);
            for byte in text
                .char_indices()
                .map(|(i, _)| i)
                .chain(std::iter::once(text.len()))
            {
                let to = TypedPoint { block, byte };
                type_on(&mut shown, &blocks, from, to);
                assert_eq!(shown, typed_blocks(&blocks, to));
                if let Some((index, _)) = typed_place(&shown) {
                    assert!(index < block_texts(&shown).len());
                }
                from = to;
            }
        }
        assert_eq!(shown, blocks);
        assert_eq!(from, typed_end(&blocks));
    }
}

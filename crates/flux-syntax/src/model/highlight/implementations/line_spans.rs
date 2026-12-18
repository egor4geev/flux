use std::ops::Range;
use std::sync::Arc;

use flux_core::Rope;
use flux_core::text::line_ending_len;
use tree_sitter::Tree;

use crate::HighlightSpan;
use crate::model::highlight::{FlatSpan, HighlightMaps, clip, flat_spans, overlay};
use crate::model::injection::Layer;
use crate::model::language::Language;
use crate::model::text::CharCounter;

/// Spans for the lines `lines` (ropey lines, as in the editor). The result is one vector per
/// existing line of the range: lines past the end of the text are dropped.
///
/// Also works with a tree that has been edited but not yet parsed: node offsets are clamped to the
/// text length and to character boundaries.
pub(crate) fn highlight_lines(
    tree: Option<&Tree>,
    language: &Arc<Language>,
    layers: &[Layer],
    text: &Rope,
    lines: Range<usize>,
    maps: &(impl HighlightMaps + ?Sized),
) -> Vec<Vec<HighlightSpan>> {
    let last = lines.end.min(text.len_lines());
    let first = lines.start.min(last);
    let mut result = vec![Vec::new(); last - first];
    // Without a tree we do not touch the query: compiling it (up to ~20 ms) must not happen on the
    // UI thread before the first parse; the background ParseJob::run does it.
    let Some(tree) = tree else {
        return result;
    };
    let Some(map) = maps.map_for(language) else {
        return result;
    };
    let Some(query) = language.query() else {
        return result;
    };
    let range = text.line_to_byte(first)..text.line_to_byte(last);
    if range.is_empty() {
        return result;
    }
    // The content spans of the layers embedded in a host (`None` — the document) near the lines.
    let contents = |host: Option<usize>| -> Vec<Range<usize>> {
        layers
            .iter()
            .filter(|layer| layer.parent() == host && layer.tree.is_some())
            .flat_map(Layer::contents)
            .filter(|content| content.start < range.end && content.end > range.start)
            .cloned()
            .collect()
    };
    let precedence = language.precedence();
    let mut spans = flat_spans(
        tree,
        query,
        precedence,
        text,
        range.clone(),
        map,
        &contents(None),
    );
    // Parents come before children: an inner document paints over the one it is in.
    for (index, layer) in layers.iter().enumerate() {
        let Some(layer_tree) = &layer.tree else {
            continue;
        };
        let span = layer.span();
        if span.end <= range.start || span.start >= range.end {
            continue;
        }
        let (Some(map), Some(query)) = (
            maps.map_for(&layer.language),
            layer.language.compiled_query(),
        ) else {
            continue;
        };
        let holes: Vec<Range<usize>> = layer
            .ranges()
            .map(|r| r.start_byte.max(range.start)..r.end_byte.min(range.end))
            .filter(|hole| hole.start < hole.end)
            .collect();
        if holes.is_empty() {
            continue;
        }
        let precedence = layer.language.precedence();
        let inner = flat_spans(
            layer_tree,
            query,
            precedence,
            text,
            range.clone(),
            map,
            &contents(Some(index)),
        );
        let inner = clip(inner, &holes);
        let painted: Vec<Range<usize>> = inner.iter().map(|(span, _)| span.clone()).collect();
        spans = overlay(spans, &painted, inner);
    }
    split_into_lines(text, first..last, &spans, &mut result);
    result
}

/// Splits byte spans by lines and converts them to character columns.
fn split_into_lines(
    text: &Rope,
    lines: Range<usize>,
    spans: &[FlatSpan],
    result: &mut [Vec<HighlightSpan>],
) {
    let mut counter = CharCounter::new(text, text.line_to_byte(lines.start));
    let mut next = 0;
    for (line, line_spans) in lines.zip(result.iter_mut()) {
        let line_start = text.line_to_byte(line);
        let content_end = content_end_byte(text, line);
        let line_column = counter.chars_to(line_start);
        while next < spans.len() && spans[next].0.end <= line_start {
            next += 1;
        }
        for (span, highlight) in &spans[next..] {
            if span.start >= content_end {
                break;
            }
            let start = span.start.max(line_start);
            let end = span.end.min(content_end);
            if start >= end {
                continue;
            }
            let start = counter.chars_to(start) - line_column;
            let end = counter.chars_to(end) - line_column;
            if start < end {
                line_spans.push(HighlightSpan {
                    start,
                    end,
                    highlight: *highlight,
                });
            }
        }
    }
}

/// Byte offset of the end of the line's content, before its line break.
fn content_end_byte(text: &Rope, line: usize) -> usize {
    let slice = text.line(line);
    let len = slice.len_chars();
    let ending: usize = (len - line_ending_len(slice)..len)
        .map(|i| slice.char(i).len_utf8())
        .sum();
    text.line_to_byte(line + 1) - ending
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_content_excludes_any_line_ending() {
        let text = Rope::from_str("ab\r\nв\nc\u{2028}d\re\u{85}");
        let ends: Vec<usize> = (0..text.len_lines())
            .map(|l| content_end_byte(&text, l))
            .collect();
        assert_eq!(ends, vec![2, 6, 8, 12, 14, 16]);
    }
}

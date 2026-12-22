use std::ops::Range;

use flux_core::Rope;
use tree_sitter::{Node, Query, QueryCursor, StreamingIterator, Tree};

use crate::model::highlight::{Capture, HighlightMap};
use crate::model::text::byte_chunks;
use crate::{Highlight, Precedence};

/// How many unfinished matches the query cursor holds. A guard against pathological files, as in
/// Helix: excess matches are dropped.
const MATCH_LIMIT: u32 = 256;

/// `spans` within `holes` (sorted, without overlaps).
pub(in crate::model::highlight) fn clip(
    spans: Vec<FlatSpan>,
    holes: &[Range<usize>],
) -> Vec<FlatSpan> {
    let mut clipped = Vec::with_capacity(spans.len());
    let mut first = 0;
    for (span, highlight) in spans {
        while first < holes.len() && holes[first].end <= span.start {
            first += 1;
        }
        for hole in holes[first..]
            .iter()
            .take_while(|hole| hole.start < span.end)
        {
            let start = span.start.max(hole.start);
            let end = span.end.min(hole.end);
            if start < end {
                clipped.push((start..end, highlight));
            }
        }
    }
    clipped
}

/// `base` with `holes` cut out of it and `top` (within the holes) put in: sorted spans without
/// overlaps.
pub(in crate::model::highlight) fn overlay(
    base: Vec<FlatSpan>,
    holes: &[Range<usize>],
    top: Vec<FlatSpan>,
) -> Vec<FlatSpan> {
    let mut spans = Vec::with_capacity(base.len() + top.len());
    let mut first = 0;
    for (span, highlight) in base {
        while first < holes.len() && holes[first].end <= span.start {
            first += 1;
        }
        let mut start = span.start;
        for hole in holes[first..]
            .iter()
            .take_while(|hole| hole.start < span.end)
        {
            if start < hole.start {
                spans.push((start..hole.start, highlight));
            }
            start = start.max(hole.end);
        }
        if start < span.end {
            spans.push((start..span.end, highlight));
        }
    }
    spans.extend(top);
    spans.sort_by_key(|(span, _)| span.start);
    spans
}

/// A span without overlaps, in bytes.
pub(in crate::model::highlight) type FlatSpan = (Range<usize>, Highlight);

/// Non-overlapping sorted spans within `range`. The captures of nodes within one of `embedded`
/// (the content of an embedded document) are left out: that text is the embedded language's.
pub(in crate::model::highlight) fn flat_spans(
    tree: &Tree,
    query: &Query,
    precedence: Precedence,
    text: &Rope,
    range: Range<usize>,
    map: &HighlightMap,
    embedded: &[Range<usize>],
) -> Vec<FlatSpan> {
    let len = text.len_bytes();
    let mut cursor = QueryCursor::new();
    cursor.set_match_limit(MATCH_LIMIT);
    cursor.set_byte_range(range.clone());
    let text_provider = |node: Node| byte_chunks(text, node.byte_range());
    let mut matches = cursor.captures(query, tree.root_node(), text_provider);
    let mut captures = Vec::new();
    while let Some((m, index)) = matches.next() {
        let capture = m.captures()[*index];
        let Some(highlight) = map.get(capture.index) else {
            continue;
        };
        let node = capture.node.byte_range();
        if embedded
            .iter()
            .any(|content| content.start <= node.start && node.end <= content.end)
        {
            continue;
        }
        let end = node.end.min(len);
        let start = node.start.min(end);
        if start < end && start < range.end && end > range.start {
            captures.push(Capture {
                start,
                end,
                node: capture.node.id(),
                highlight,
            });
        }
    }
    resolve_overlaps(captures, precedence, range)
}

/// Resolves overlaps as tree-sitter-highlight does. `captures` are in query cursor order: by start,
/// and for equal starts, by pattern number. Each capture "paints" its own span on top of all the
/// previous ones, so:
/// - a nested capture that starts later overrides the enclosing one on its own span;
/// - among identical ranges, the later pattern wins;
/// - with a shared start, an enclosing capture from a later pattern covers the nested one: this is
///   how `(pair (bare_key)) @property` recolors the key in TOML.
///
/// For queries written for "early pattern wins" ([`Precedence::FirstPattern`]), only the first of
/// consecutive captures of the same node is kept, as in tree-sitter-highlight before 0.21.
fn resolve_overlaps(
    mut captures: Vec<Capture>,
    precedence: Precedence,
    range: Range<usize>,
) -> Vec<FlatSpan> {
    if precedence == Precedence::FirstPattern {
        captures.dedup_by(|later, kept| later.node == kept.node);
    }
    // The cursor already yields captures by start; the stable sort merely serves as a safety net,
    // leaving the order of captures that share a start unchanged.
    captures.sort_by_key(|capture| capture.start);

    let mut spans = Vec::with_capacity(captures.len());
    // Started spans in start order: the top one is the visible one. Ended ones are popped once they
    // reach the top.
    let mut stack: Vec<(usize, Highlight)> = Vec::new();
    let mut pos = range.start;
    let mut next = 0;
    loop {
        while let Some(capture) = captures.get(next)
            && capture.start <= pos
        {
            stack.push((capture.end, capture.highlight));
            next += 1;
        }
        while stack.last().is_some_and(|&(end, _)| end <= pos) {
            stack.pop();
        }
        // The next boundary: the start of the next capture or the end of the visible one.
        let boundary = match (captures.get(next), stack.last()) {
            (None, None) => break,
            (Some(capture), None) => capture.start,
            (None, Some(&(end, _))) => end,
            (Some(capture), Some(&(end, _))) => capture.start.min(end),
        };
        if let Some(&(_, highlight)) = stack.last() {
            push_span(&mut spans, pos..boundary, highlight, &range);
        }
        pos = boundary;
    }
    spans
}

/// Adds a span clipped to `range`; merges it with an adjacent one that has the same scope.
fn push_span(
    spans: &mut Vec<FlatSpan>,
    span: Range<usize>,
    highlight: Highlight,
    range: &Range<usize>,
) {
    let start = span.start.max(range.start);
    let end = span.end.min(range.end);
    if start >= end {
        return;
    }
    if let Some((last, last_highlight)) = spans.last_mut()
        && last.end == start
        && *last_highlight == highlight
    {
        last.end = end;
        return;
    }
    spans.push((start..end, highlight));
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYWORD: Highlight = Highlight(0);

    const STRING: Highlight = Highlight(1);

    const COMMENT: Highlight = Highlight(2);

    /// A capture of node `node`; in the tests a node is just a number.
    fn capture(range: Range<usize>, node: usize, highlight: Highlight) -> Capture {
        Capture {
            start: range.start,
            end: range.end,
            node,
            highlight,
        }
    }

    #[test]
    fn nested_capture_wins_on_its_part() {
        // In cursor order: by start.
        let spans = resolve_overlaps(
            vec![
                capture(0..10, 1, KEYWORD),
                capture(2..4, 2, STRING),
                capture(5..7, 3, COMMENT),
            ],
            Precedence::LastPattern,
            0..100,
        );
        assert_eq!(
            spans,
            vec![
                (0..2, KEYWORD),
                (2..4, STRING),
                (4..5, KEYWORD),
                (5..7, COMMENT),
                (7..10, KEYWORD),
            ]
        );
    }

    #[test]
    fn same_node_goes_by_precedence() {
        // One node, two patterns: the cursor yields them by pattern number.
        let captures = vec![capture(3..8, 1, STRING), capture(3..8, 1, COMMENT)];
        let last = resolve_overlaps(captures.clone(), Precedence::LastPattern, 0..100);
        assert_eq!(last, vec![(3..8, COMMENT)]);
        let first = resolve_overlaps(captures, Precedence::FirstPattern, 0..100);
        assert_eq!(first, vec![(3..8, STRING)]);
    }

    #[test]
    fn common_start_goes_by_cursor_order() {
        // The nested node has the earlier pattern: the enclosing one paints over it entirely.
        let spans = resolve_overlaps(
            vec![capture(0..4, 1, STRING), capture(0..10, 2, KEYWORD)],
            Precedence::LastPattern,
            0..100,
        );
        assert_eq!(spans, vec![(0..10, KEYWORD)]);
        // The enclosing one comes first: the nested one is visible on its own span.
        let spans = resolve_overlaps(
            vec![capture(0..10, 2, KEYWORD), capture(0..4, 1, STRING)],
            Precedence::LastPattern,
            0..100,
        );
        assert_eq!(spans, vec![(0..4, STRING), (4..10, KEYWORD)]);
    }

    #[test]
    fn spans_are_clipped_and_merged() {
        let spans = resolve_overlaps(
            vec![
                capture(0..5, 1, KEYWORD),
                capture(5..9, 2, KEYWORD),
                capture(9..30, 3, STRING),
                capture(12..14, 4, STRING),
            ],
            Precedence::LastPattern,
            3..20,
        );
        assert_eq!(spans, vec![(3..9, KEYWORD), (9..20, STRING)]);
    }

    #[test]
    fn partial_overlap_paints_in_order() {
        // This cannot happen in a parsed tree, but can in a stale one.
        let spans = resolve_overlaps(
            vec![
                capture(0..5, 1, KEYWORD),
                capture(3..8, 2, STRING),
                capture(6..9, 3, COMMENT),
            ],
            Precedence::LastPattern,
            0..100,
        );
        assert_eq!(
            spans,
            vec![(0..3, KEYWORD), (3..6, STRING), (6..9, COMMENT)]
        );
    }

    #[test]
    fn buried_capture_does_not_resurface_after_its_end() {
        // A is outside, B is inside, C starts inside B and extends past A.
        let spans = resolve_overlaps(
            vec![
                capture(0..10, 1, KEYWORD),
                capture(2..6, 2, STRING),
                capture(4..12, 3, COMMENT),
            ],
            Precedence::LastPattern,
            0..100,
        );
        assert_eq!(
            spans,
            vec![(0..2, KEYWORD), (2..4, STRING), (4..12, COMMENT)]
        );
    }

    #[test]
    fn an_embedded_document_paints_over_its_host() {
        // The host: a string over 3..20 around the embedded text 5..10 and 12..15 (10..12 is a
        // child of the content node, the host's).
        let base = vec![(0..3, KEYWORD), (3..20, STRING)];
        let holes = [5..10, 12..15];
        let inner = clip(vec![(4..7, COMMENT), (8..14, KEYWORD)], &holes);
        assert_eq!(
            inner,
            vec![(5..7, COMMENT), (8..10, KEYWORD), (12..14, KEYWORD)]
        );
        let painted: Vec<Range<usize>> = inner.iter().map(|(span, _)| span.clone()).collect();
        // Where the embedded language has nothing to say, the host's string shows through.
        assert_eq!(
            overlay(base, &painted, inner),
            vec![
                (0..3, KEYWORD),
                (3..5, STRING),
                (5..7, COMMENT),
                (7..8, STRING),
                (8..10, KEYWORD),
                (10..12, STRING),
                (12..14, KEYWORD),
                (14..20, STRING),
            ]
        );
    }
}

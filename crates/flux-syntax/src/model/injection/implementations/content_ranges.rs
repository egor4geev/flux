use std::ops::Range;
use std::sync::Arc;

use flux_core::Rope;
use tree_sitter::{Node, Point, QueryCursor, StreamingIterator, Tree};

use crate::model::injection::{Found, InjectionQuery, Part};
use crate::model::language::injected_language;
use crate::model::text::byte_chunks;

/// At most this many unfinished matches of an injections query, as for highlighting.
const MATCH_LIMIT: u32 = 256;

/// More regions than this are searched as one, from the first to the last.
const MAX_REGIONS: usize = 16;

/// The injections a query finds in `tree`, within `regions` (or everywhere): those of installed
/// languages with text in the host's ranges.
pub(in crate::model::injection) fn find(
    query: &InjectionQuery,
    tree: &Tree,
    text: &Rope,
    host_ranges: Option<&[tree_sitter::Range]>,
    regions: Option<&[Range<usize>]>,
) -> Vec<Found> {
    let windows: Vec<Range<usize>> = match regions {
        None => std::iter::once(0..usize::MAX).collect(),
        Some([]) => Vec::new(),
        Some(regions) if regions.len() > MAX_REGIONS => {
            std::iter::once(regions[0].start..regions[regions.len() - 1].end).collect()
        }
        Some(regions) => regions.to_vec(),
    };
    let mut cursor = QueryCursor::new();
    cursor.set_match_limit(MATCH_LIMIT);
    let mut found: Vec<Found> = Vec::new();
    for window in windows {
        // A node that ends where the region starts is touched by it too.
        cursor.set_byte_range(window.start.saturating_sub(1)..window.end.saturating_add(1));
        let text_provider = |node: Node| byte_chunks(text, node.byte_range());
        let mut matches = cursor.matches(&query.query, tree.root_node(), text_provider);
        while let Some(m) = matches.next() {
            let settings = &query.patterns[m.pattern_index];
            let name = settings.language.clone().or_else(|| {
                let index = query.language?;
                let node = m.nodes_for_capture_index(index).next()?;
                node_text(text, node)
            });
            let Some(language) = name.as_deref().and_then(injected_language) else {
                continue;
            };
            if language.grammar_failed() {
                continue;
            }
            let content: Vec<Node> = m.nodes_for_capture_index(query.content).collect();
            if content.is_empty() {
                continue;
            }
            let mut ranges = intersect_ranges(host_ranges, &content, settings.include_children);
            // Zero-width children (Markdown's line starts) leave ranges that touch: one is enough.
            ranges.dedup_by(|next, range| {
                let touch = range.end_byte == next.start_byte;
                if touch {
                    range.end_byte = next.end_byte;
                    range.end_point = next.end_point;
                }
                touch
            });
            if ranges
                .iter()
                .all(|range| range.start_byte >= range.end_byte)
            {
                continue;
            }
            let start = m.captures().iter().map(|c| c.node.start_byte()).min();
            let end = m.captures().iter().map(|c| c.node.end_byte()).max();
            let content_start = content.iter().map(Node::start_byte).min();
            let content_end = content.iter().map(Node::end_byte).max();
            let part = Part {
                extent: start.unwrap_or(0)..end.unwrap_or(0),
                content: content_start.unwrap_or(0)..content_end.unwrap_or(0),
                ranges,
            };
            let combined = settings.combined.then_some(m.pattern_index);
            let duplicate = found.iter().any(|known| {
                known.combined == combined
                    && Arc::ptr_eq(&known.language, &language)
                    && known.part.ranges == part.ranges
            });
            if !duplicate {
                found.push(Found {
                    language,
                    combined,
                    part,
                });
            }
        }
    }
    found
}

/// The text of a node naming a language, without spaces and quotes around it (`"ts"` → `ts`);
/// short, so a whole block isn't copied by mistake.
fn node_text(text: &Rope, node: Node) -> Option<String> {
    let range = node.byte_range();
    if range.len() > 64 {
        return None;
    }
    let bytes: Vec<u8> = byte_chunks(text, range).flatten().copied().collect();
    let name = String::from_utf8(bytes).ok()?;
    let name = name.trim();
    let unquoted = ['"', '\'', '`'].iter().find_map(|&quote| {
        name.strip_prefix(quote)
            .and_then(|inner| inner.strip_suffix(quote))
    });
    Some(unquoted.unwrap_or(name).trim().to_string())
}

/// The ranges of the content nodes, without their named children unless `include_children`,
/// within the host's ranges (`None` — the whole document): an embedded document never takes text
/// its host doesn't have (the `>` of a quote around a code block). As in tree-sitter-highlight.
fn intersect_ranges(
    host_ranges: Option<&[tree_sitter::Range]>,
    nodes: &[Node],
    include_children: bool,
) -> Vec<tree_sitter::Range> {
    const WHOLE: tree_sitter::Range = tree_sitter::Range {
        start_byte: 0,
        end_byte: usize::MAX,
        start_point: Point { row: 0, column: 0 },
        end_point: Point {
            row: usize::MAX,
            column: usize::MAX,
        },
    };
    let host_ranges = host_ranges.unwrap_or(std::slice::from_ref(&WHOLE));
    let mut result = Vec::new();
    let mut hosts = host_ranges.iter();
    let Some(mut host) = hosts.next() else {
        return result;
    };
    for node in nodes {
        let mut cursor = node.walk();
        let mut preceding_end = (node.start_byte(), node.start_position());
        let following = tree_sitter::Range {
            start_byte: node.end_byte(),
            start_point: node.end_position(),
            end_byte: usize::MAX,
            end_point: WHOLE.end_point,
        };
        // Named children only: the punctuation a grammar leaves as anonymous tokens in the
        // content (Markdown's code) is the content's text.
        let children: Vec<tree_sitter::Range> = if include_children {
            Vec::new()
        } else {
            node.named_children(&mut cursor)
                .map(|child| child.range())
                .collect()
        };
        for excluded in children.into_iter().chain(std::iter::once(following)) {
            let mut range = tree_sitter::Range {
                start_byte: preceding_end.0,
                start_point: preceding_end.1,
                end_byte: excluded.start_byte,
                end_point: excluded.start_point,
            };
            preceding_end = (excluded.end_byte, excluded.end_point);
            if range.end_byte < host.start_byte {
                continue;
            }
            while host.start_byte <= range.end_byte {
                if host.end_byte > range.start_byte {
                    if range.start_byte < host.start_byte {
                        range.start_byte = host.start_byte;
                        range.start_point = host.start_point;
                    }
                    if host.end_byte < range.end_byte {
                        if range.start_byte < host.end_byte {
                            result.push(tree_sitter::Range {
                                end_byte: host.end_byte,
                                end_point: host.end_point,
                                ..range
                            });
                        }
                        range.start_byte = host.end_byte;
                        range.start_point = host.end_point;
                    } else {
                        if range.start_byte < range.end_byte {
                            result.push(range);
                        }
                        break;
                    }
                }
                match hosts.next() {
                    Some(next) => host = next,
                    None => return result,
                }
            }
        }
    }
    result
}

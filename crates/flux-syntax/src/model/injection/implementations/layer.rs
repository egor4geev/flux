use std::ops::Range;

use crate::model::injection::Layer;

impl Layer {
    /// The ranges of the text it is made of, in order.
    pub(crate) fn ranges(&self) -> impl Iterator<Item = &tree_sitter::Range> {
        self.parts.iter().flat_map(|part| &part.ranges)
    }

    /// The layer it is embedded in; `None` — the document.
    pub(crate) fn parent(&self) -> Option<usize> {
        self.parent
    }

    /// The spans of its content nodes, one per match.
    pub(crate) fn contents(&self) -> impl Iterator<Item = &Range<usize>> {
        self.parts.iter().map(|part| &part.content)
    }

    /// From the start of its first range to the end of its last one.
    pub(crate) fn span(&self) -> Range<usize> {
        let start = self.ranges().map(|range| range.start_byte).min();
        let end = self.ranges().map(|range| range.end_byte).max();
        start.unwrap_or(0)..end.unwrap_or(0)
    }

    /// The ranges, sorted and without overlaps, as a parser takes them.
    pub(in crate::model::injection) fn included_ranges(&self) -> Vec<tree_sitter::Range> {
        let mut ranges: Vec<tree_sitter::Range> = self
            .ranges()
            .filter(|range| range.start_byte < range.end_byte)
            .copied()
            .collect();
        ranges.sort_by_key(|range| range.start_byte);
        let mut end = 0;
        ranges.retain(|range| {
            let keep = range.start_byte >= end;
            if keep {
                end = range.end_byte;
            }
            keep
        });
        ranges
    }
}

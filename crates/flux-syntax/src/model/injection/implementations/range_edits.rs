use std::ops::Range;

use tree_sitter::{InputEdit, Point};

use crate::model::injection::Layer;

/// Shifts the layers by the edits of one change (ascending, in the old text's coordinates; applied
/// last first, as to the tree) and marks those whose text they touch.
pub(crate) fn edit_layers(layers: &mut [Layer], edits: &[InputEdit]) {
    for layer in layers {
        for edit in edits.iter().rev() {
            if layer.ranges().any(|range| {
                edit.start_byte <= range.end_byte && edit.old_end_byte >= range.start_byte
            }) {
                layer.dirty = true;
            }
            for part in &mut layer.parts {
                part.extent = edit_bytes(&part.extent, edit);
                part.content = edit_bytes(&part.content, edit);
                for range in &mut part.ranges {
                    let (start_byte, start_point) =
                        edit_position(range.start_byte, range.start_point, edit);
                    let (end_byte, end_point) =
                        edit_position(range.end_byte, range.end_point, edit);
                    *range = tree_sitter::Range {
                        start_byte,
                        end_byte,
                        start_point,
                        end_point,
                    };
                }
            }
            if let Some(tree) = &mut layer.tree {
                tree.edit(edit);
            }
        }
    }
}

/// A byte range after an edit, as tree-sitter moves included ranges.
pub(crate) fn edit_bytes(range: &Range<usize>, edit: &InputEdit) -> Range<usize> {
    let start = edit_byte(range.start, edit);
    start..edit_byte(range.end, edit).max(start)
}

/// A byte after an edit: one after the replaced text moves with it, one inside it goes to its start.
fn edit_byte(byte: usize, edit: &InputEdit) -> usize {
    if byte >= edit.old_end_byte {
        byte - edit.old_end_byte + edit.new_end_byte
    } else {
        byte.min(edit.start_byte)
    }
}

/// [`edit_byte`] with the point.
fn edit_position(byte: usize, point: Point, edit: &InputEdit) -> (usize, Point) {
    if byte >= edit.old_end_byte {
        let old_end = edit.old_end_position;
        let new_end = edit.new_end_position;
        let moved = if point.row > old_end.row {
            Point {
                row: new_end.row + (point.row - old_end.row),
                column: point.column,
            }
        } else {
            Point {
                row: new_end.row,
                column: new_end.column + point.column.saturating_sub(old_end.column),
            }
        };
        (edit_byte(byte, edit), moved)
    } else if byte > edit.start_byte {
        (edit.start_byte, edit.start_position)
    } else {
        (byte, point)
    }
}

/// Byte ranges sorted, with the overlapping and adjacent ones merged.
pub(crate) fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: usize, old_end: usize, new_end: usize) -> InputEdit {
        let point = |byte: usize| Point {
            row: 0,
            column: byte,
        };
        InputEdit {
            start_byte: start,
            old_end_byte: old_end,
            new_end_byte: new_end,
            start_position: point(start),
            old_end_position: point(old_end),
            new_end_position: point(new_end),
        }
    }

    #[test]
    fn byte_ranges_move_like_included_ranges() {
        // Before, after, around, inside, and an insertion at each end.
        assert_eq!(edit_bytes(&(0..5), &edit(10, 12, 20)), 0..5);
        assert_eq!(edit_bytes(&(20..30), &edit(10, 12, 20)), 28..38);
        assert_eq!(edit_bytes(&(5..30), &edit(10, 12, 20)), 5..38);
        assert_eq!(edit_bytes(&(11..12), &edit(10, 15, 10)), 10..10);
        assert_eq!(edit_bytes(&(10..20), &edit(10, 10, 13)), 13..23);
        assert_eq!(edit_bytes(&(10..20), &edit(20, 20, 23)), 10..23);
    }

    #[test]
    fn ranges_merge() {
        assert_eq!(
            merge_ranges(vec![8..9, 0..2, 1..4, 4..5, 7..7]),
            vec![0..5, 7..7, 8..9]
        );
    }
}

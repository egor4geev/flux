//! The block of an editor's line, for the scroll sync.

use crate::editor::model::markdown_preview::DocBlock;

// --- Scroll sync ---

/// The block at the editor's top line `line` (fractional, 0-based) and how far into it, 0–1: the
/// first block whose lines reach past `line`.
pub fn block_at_line(blocks: &[DocBlock], line: f32) -> Option<(usize, f32)> {
    if blocks.is_empty() {
        return None;
    }
    let index = blocks.partition_point(|block| (block.lines.end as f32) <= line);
    if index >= blocks.len() {
        return Some((blocks.len() - 1, 1.));
    }
    let block = &blocks[index];
    let start = block.lines.start as f32;
    let len = (block.lines.end - block.lines.start).max(1) as f32;
    Some((index, ((line - start) / len).clamp(0., 1.)))
}

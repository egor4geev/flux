use std::ops::Range;

use crate::diff::line_ranges;
use crate::model::merge3::{Chunk, ChunkKind};

/// The merge as the merge tool opens it: every non-conflicting change applied (ours, theirs, the
/// same on both sides), the base lines left in each conflict. Returns the text and each chunk's
/// line range in it.
pub fn initial_result(
    base: &str,
    ours: &str,
    theirs: &str,
    chunks: &[Chunk],
) -> (String, Vec<Range<u32>>) {
    let base_lines = line_ranges(base);
    let ours_lines = line_ranges(ours);
    let theirs_lines = line_ranges(theirs);
    let mut text = String::with_capacity(base.len().max(ours.len()).max(theirs.len()));
    let mut ranges = Vec::with_capacity(chunks.len());
    let mut at = 0u32;
    let mut line = 0u32;
    for chunk in chunks {
        let same = at..chunk.base.start;
        text.push_str(lines(base, &base_lines, &same));
        line += same.len() as u32;
        let (source, source_lines, range) = match chunk.kind {
            ChunkKind::Ours | ChunkKind::Both => (ours, &ours_lines, &chunk.ours),
            ChunkKind::Theirs => (theirs, &theirs_lines, &chunk.theirs),
            ChunkKind::Conflict => (base, &base_lines, &chunk.base),
        };
        text.push_str(lines(source, source_lines, range));
        ranges.push(line..line + range.len() as u32);
        line += range.len() as u32;
        at = chunk.base.end;
    }
    text.push_str(lines(base, &base_lines, &(at..base_lines.len() as u32)));
    (text, ranges)
}

/// The text of lines `range` (with their line breaks); lines past the end are empty.
pub fn lines<'a>(text: &'a str, ranges: &[Range<usize>], range: &Range<u32>) -> &'a str {
    let start = range.start as usize;
    let end = (range.end as usize).min(ranges.len());
    if start >= end {
        return "";
    }
    &text[ranges[start].start..ranges[end - 1].end]
}

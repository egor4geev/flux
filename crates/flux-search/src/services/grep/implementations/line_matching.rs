use std::ops::Range;

use crate::services::grep::LineMatch;

pub(in crate::services::grep) fn trim_line_terminator(bytes: &[u8]) -> &[u8] {
    let bytes = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    bytes.strip_suffix(b"\r").unwrap_or(bytes)
}

/// The line to display: the text (invalid UTF-8 is replaced with U+FFFD), match columns in
/// characters, and the window for a long line.
pub(in crate::services::grep) fn line_match(
    line: usize,
    bytes: &[u8],
    matches: &[Range<usize>],
    max_line_chars: usize,
) -> LineMatch {
    let text = String::from_utf8_lossy(bytes);
    // Columns are computed on the text after replacement: byte offsets refer to the original bytes,
    // so for each one we take the length in characters of the prefix before it.
    let column = |byte: usize| String::from_utf8_lossy(&bytes[..byte]).chars().count();
    let ranges: Vec<Range<usize>> = match std::str::from_utf8(bytes) {
        Ok(valid) => {
            let mut chars = crate::buffer::CharCounter::new(valid);
            matches.iter().map(|m| chars.range(m.clone())).collect()
        }
        Err(_) => matches
            .iter()
            .map(|m| column(m.start)..column(m.end))
            .collect(),
    };
    let len = text.chars().count();
    if max_line_chars == 0 || len <= max_line_chars {
        return LineMatch {
            line,
            text: text.into_owned(),
            column_offset: 0,
            ranges,
        };
    }
    // Window: the first match is placed a fifth of the width from the left edge, but not past the
    // end.
    let first = ranges[0].start;
    let start = first
        .saturating_sub(max_line_chars / 5)
        .min(len - max_line_chars);
    let end = start + max_line_chars;
    let window: String = text.chars().skip(start).take(max_line_chars).collect();
    let ranges = ranges
        .iter()
        .filter(|range| range.end > start && range.start < end)
        .map(|range| range.start.max(start) - start..range.end.min(end) - start)
        .collect();
    LineMatch {
        line,
        text: window,
        column_offset: start,
        ranges,
    }
}

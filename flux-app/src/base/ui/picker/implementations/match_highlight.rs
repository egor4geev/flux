//! The matched characters of a row, highlighted.

use std::ops::Range;

use gpui::{HighlightStyle, Hsla, SharedString, StyledText};

/// Text with highlighted characters: `positions` are `char` indices (as in
/// `flux_search::FuzzyMatch`), highlighted with `color`.
pub fn highlighted_text(
    text: impl Into<SharedString>,
    positions: &[usize],
    color: Hsla,
) -> StyledText {
    let text = text.into();
    let style = HighlightStyle {
        color: Some(color),
        ..Default::default()
    };
    let ranges = byte_ranges(&text, positions);
    StyledText::new(text).with_highlights(ranges.into_iter().map(|range| (range, style)))
}

/// Converts character indices to byte ranges, with adjacent characters merged into a single range.
/// Indices past the end of the string are discarded.
pub fn byte_ranges(text: &str, positions: &[usize]) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut positions = positions.iter().copied().peekable();
    for (index, (byte, c)) in text.char_indices().enumerate() {
        while positions.next_if(|&p| p < index).is_some() {}
        if positions.next_if_eq(&index).is_none() {
            continue;
        }
        let end = byte + c.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == byte => last.end = end,
            _ => ranges.push(byte..end),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_become_merged_byte_ranges() {
        assert_eq!(byte_ranges("move left", &[0, 1, 5]), vec![0..2, 5..6]);
        assert_eq!(byte_ranges("abc", &[]), Vec::<Range<usize>>::new());
        // "п" and "ф" are 2 bytes each.
        assert_eq!(byte_ranges("путь к файлу", &[0, 7]), vec![0..2, 12..14]);
        // Duplicates and indices past the end of the string are tolerated.
        assert_eq!(byte_ranges("ab", &[1, 1, 9]), vec![1..2]);
    }
}

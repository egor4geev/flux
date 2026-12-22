use flux_core::Rope;

/// Character indices of VT, FF, NEL, LS, and PS, ascending. A rope chunk never splits a
/// character, so a multibyte sequence is always within one chunk.
pub(in crate::model::position) fn extra_breaks(text: &Rope) -> Vec<usize> {
    let mut bytes_found = Vec::new();
    let mut chunk_start = 0;
    for chunk in text.chunks() {
        let bytes = chunk.as_bytes();
        let at = |i: usize| bytes.get(i).copied();
        for i in memchr::memchr3_iter(0x0B, 0x0C, 0xC2, bytes) {
            // NEL is C2 85.
            if bytes[i] != 0xC2 || at(i + 1) == Some(0x85) {
                bytes_found.push(chunk_start + i);
            }
        }
        // LS and PS are E2 80 A8 and E2 80 A9.
        for i in memchr::memchr_iter(0xE2, bytes) {
            if at(i + 1) == Some(0x80) && matches!(at(i + 2), Some(0xA8 | 0xA9)) {
                bytes_found.push(chunk_start + i);
            }
        }
        chunk_start += bytes.len();
    }
    bytes_found.sort_unstable();
    bytes_found
        .into_iter()
        .map(|byte| text.byte_to_char(byte))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_breaks_are_found_across_chunks() {
        // Long enough for several rope chunks.
        let source = "ab\u{2028}cd\u{85}é—\u{c}".repeat(500);
        let text = Rope::from(source.as_str());
        assert!(text.chunks().count() > 1);
        let expected: Vec<usize> = source
            .chars()
            .enumerate()
            .filter(|(_, c)| matches!(c, '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(extra_breaks(&text), expected);
    }
}

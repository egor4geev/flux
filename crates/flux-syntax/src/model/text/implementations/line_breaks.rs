use flux_core::Rope;

/// The number of `\n` in the text. tree-sitter splits lines only on them.
pub(crate) fn count_newlines(text: &Rope) -> usize {
    text.chunks()
        .map(|chunk| count_byte(chunk.as_bytes(), b'\n'))
        .sum()
}

pub(crate) fn count_byte(bytes: &[u8], needle: u8) -> usize {
    bytes.iter().filter(|&&b| b == needle).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_newlines_only() {
        let text = Rope::from_str("a\nb\r\nc\rd\u{2028}e\u{c}f\n");
        assert_eq!(count_newlines(&text), 3);
    }
}

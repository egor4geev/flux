/// UTF-16 length of UTF-8 text: one unit per character, two for those outside the BMP (four-byte
/// sequences).
pub(in crate::services::sync) fn utf16_len(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .map(|&b| ((b & 0xC0) != 0x80) as u32 + (b >= 0xF0) as u32)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_length_of_utf8() {
        assert_eq!(utf16_len("aЯ😀é—".as_bytes()), 6);
    }
}

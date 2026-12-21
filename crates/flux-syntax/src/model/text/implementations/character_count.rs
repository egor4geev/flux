/// The leading bytes of UTF-8 characters: all bytes except the continuation bytes `0b10xx_xxxx`.
pub(in crate::model::text) fn count_char_starts(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| (b as i8) >= -0x40).count()
}

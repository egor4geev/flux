use std::ops::Range;

use flux_core::Rope;

use crate::model::text::ByteChunks;

/// The text from byte `byte` to the end of its chunk, for the parser callback. An empty slice means
/// the end of the text.
pub(crate) fn chunk_from(text: &Rope, byte: usize) -> &[u8] {
    if byte >= text.len_bytes() {
        return &[];
    }
    // The chunk that *contains* the byte: at a seam, ropey returns the next chunk, so the slice is
    // not empty.
    let (chunk, chunk_start, _, _) = text.chunk_at_byte(byte);
    &chunk.as_bytes()[byte - chunk_start..]
}

/// The bytes of a range as rope chunks: the node text for query predicates. The range is clamped to
/// the text length: nodes of an edited but not yet parsed tree may extend past the end.
pub(crate) fn byte_chunks(text: &Rope, range: Range<usize>) -> ByteChunks<'_> {
    let end = range.end.min(text.len_bytes());
    ByteChunks {
        text,
        pos: range.start.min(end),
        end,
    }
}

#[cfg(test)]
pub(in crate::model::text) mod tests {
    use super::*;

    /// A rope of many chunks: edits in the middle fragment it.
    pub(in crate::model::text) fn chunky_rope() -> (Rope, String) {
        let mut text = Rope::new();
        let piece = "ab\nвг👍🏽\r\nx";
        for i in 0..400 {
            let at = (i * 7) % (text.len_chars() + 1);
            text.insert(at, piece);
        }
        let string = text.to_string();
        assert!(text.chunks().count() > 3);
        (text, string)
    }

    #[test]
    fn chunk_from_covers_whole_text() {
        let (text, string) = chunky_rope();
        let mut read = Vec::new();
        while read.len() < string.len() {
            let chunk = chunk_from(&text, read.len());
            assert!(!chunk.is_empty());
            read.extend_from_slice(chunk);
        }
        assert_eq!(read, string.as_bytes());
        assert!(chunk_from(&text, string.len()).is_empty());
        assert!(chunk_from(&text, string.len() + 10).is_empty());
    }

    #[test]
    fn byte_chunks_returns_exact_range() {
        let (text, string) = chunky_rope();
        let len = string.len();
        for (start, end) in [
            (0, len),
            (5, 900),
            (1000, 1001),
            (len - 3, len + 50),
            (len + 1, len + 2),
        ] {
            let got: Vec<u8> = byte_chunks(&text, start..end).flatten().copied().collect();
            let end = end.min(len);
            let start = start.min(end);
            assert_eq!(got, &string.as_bytes()[start..end]);
        }
    }
}

use crate::model::text::ByteChunks;

impl<'a> Iterator for ByteChunks<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.pos >= self.end {
            return None;
        }
        let (chunk, chunk_start, _, _) = self.text.chunk_at_byte(self.pos);
        let to = (self.end - chunk_start).min(chunk.len());
        let bytes = &chunk.as_bytes()[self.pos - chunk_start..to];
        self.pos += bytes.len();
        Some(bytes)
    }
}

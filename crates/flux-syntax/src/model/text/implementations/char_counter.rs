use flux_core::Rope;

use crate::model::text::{CharCounter, count_char_starts};

impl<'a> CharCounter<'a> {
    pub fn new(text: &'a Rope, byte: usize) -> Self {
        let byte = byte.min(text.len_bytes());
        Self {
            text,
            chunk: &[],
            chunk_start: byte,
            byte,
            chars: 0,
        }
    }

    /// How many characters start between the starting point and `byte`. An offset inside a
    /// multi-byte character counts that character: this yields a character boundary instead of a
    /// panic.
    pub fn chars_to(&mut self, byte: usize) -> usize {
        let byte = byte.min(self.text.len_bytes());
        while self.byte < byte {
            let offset = self.byte - self.chunk_start;
            if offset >= self.chunk.len() {
                let (chunk, chunk_start, _, _) = self.text.chunk_at_byte(self.byte);
                self.chunk = chunk.as_bytes();
                self.chunk_start = chunk_start;
                continue;
            }
            let to = (byte - self.chunk_start).min(self.chunk.len());
            self.chars += count_char_starts(&self.chunk[offset..to]);
            self.byte = self.chunk_start + to;
        }
        self.chars
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::text::chunky_rope;

    #[test]
    fn char_counter_matches_rope() {
        let (text, string) = chunky_rope();
        let mut counter = CharCounter::new(&text, 0);
        for (byte, _) in string.char_indices().step_by(13) {
            assert_eq!(counter.chars_to(byte), text.byte_to_char(byte));
        }
        assert_eq!(counter.chars_to(string.len() + 5), text.len_chars());
    }

    #[test]
    fn char_counter_rounds_up_inside_char() {
        let text = Rope::from_str("aж👍b");
        let mut counter = CharCounter::new(&text, 0);
        assert_eq!(counter.chars_to(2), 2, "middle of 'ж' counts it");
        assert_eq!(counter.chars_to(3), 2);
        assert_eq!(counter.chars_to(5), 3, "middle of the emoji");
        assert_eq!(counter.chars_to(7), 3);
        assert_eq!(counter.chars_to(8), 4);
    }
}

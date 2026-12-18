use std::ops::Range;

use crate::model::buffer::CharCounter;

impl<'a> CharCounter<'a> {
    pub(crate) fn new(text: &'a str) -> Self {
        Self {
            text,
            byte: 0,
            chars: 0,
        }
    }

    /// The index of the character that contains the byte `byte` (a byte in the middle of a
    /// character resolves to that character's start).
    pub(crate) fn char_at(&mut self, byte: usize) -> usize {
        let mut byte = byte.min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        if byte < self.byte {
            // By construction we never go backwards; as a safeguard, recount from the start.
            self.byte = 0;
            self.chars = 0;
        }
        self.chars += self.text[self.byte..byte].chars().count();
        self.byte = byte;
        self.chars
    }

    /// Byte range → character range; an end in the middle of a character moves to the end of that
    /// character.
    pub(crate) fn range(&mut self, bytes: Range<usize>) -> Range<usize> {
        let start = self.char_at(bytes.start);
        let mut end = bytes.end.min(self.text.len());
        while !self.text.is_char_boundary(end) {
            end += 1;
        }
        start..self.char_at(end)
    }
}

#[cfg(test)]
// The ranges in the expectations are literally lists of ranges, not `(a..b).collect()`.
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    #[test]
    fn char_counter_handles_any_offsets() {
        let text = "aы👍b";
        let mut chars = CharCounter::new(text);
        assert_eq!(chars.char_at(0), 0);
        assert_eq!(chars.char_at(1), 1);
        assert_eq!(chars.char_at(2), 1, "middle of «ы»");
        assert_eq!(chars.char_at(3), 2);
        assert_eq!(chars.range(4..6), 2..3, "end inside 👍 goes to its end");
        assert_eq!(chars.char_at(1), 1, "going back recounts");
        assert_eq!(chars.char_at(100), 4);
    }
}

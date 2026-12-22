use lsp_types::Position;

use crate::services::sync::{Advance, utf16_len};

impl Advance {
    pub(in crate::services::sync) fn feed(&mut self, text: &str) {
        let bytes = text.as_bytes();
        let mut from = 0;
        for i in memchr::memchr2_iter(b'\n', b'\r', bytes) {
            if i > from {
                self.units += utf16_len(&bytes[from..i]);
                self.after_cr = false;
            }
            if !(bytes[i] == b'\n' && self.after_cr) {
                self.lines += 1;
            }
            self.units = 0;
            self.after_cr = bytes[i] == b'\r';
            from = i + 1;
        }
        if from < bytes.len() {
            self.units += utf16_len(&bytes[from..]);
            self.after_cr = false;
        }
    }

    pub(in crate::services::sync) fn end_from(&self, start: Position) -> Position {
        if self.lines == 0 {
            Position::new(start.line, start.character + self.units)
        } else {
            Position::new(start.line + self.lines, self.units)
        }
    }
}

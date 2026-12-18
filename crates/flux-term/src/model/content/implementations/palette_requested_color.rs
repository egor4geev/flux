use crate::model::content::{Palette, Rgb};

impl Palette {
    /// The color a program asks about (OSC 4, 10, 11, 12 queries): an index of the 256-color table,
    /// then 256 + the named color (foreground, background, cursor).
    pub(crate) fn requested(&self, index: usize) -> Rgb {
        match index {
            0..256 => self.indexed(index as u8),
            256 => self.foreground,
            257 => self.background,
            _ => self.cursor,
        }
    }
}

use crate::model::content::{CellFlags, Underline};

impl CellFlags {
    /// Nothing is drawn for a blank cell with these flags (no line through or under it).
    pub fn is_plain(&self) -> bool {
        self.underline == Underline::None && !self.strikeout
    }
}

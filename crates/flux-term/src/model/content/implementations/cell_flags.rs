use alacritty_terminal::term::cell::Flags;

use crate::model::content::{CellFlags, Underline};

impl CellFlags {
    pub(crate) fn from_cell(flags: Flags) -> Self {
        let underline = if flags.contains(Flags::UNDERCURL) {
            Underline::Curly
        } else if flags.contains(Flags::DOUBLE_UNDERLINE) {
            Underline::Double
        } else if flags.contains(Flags::DOTTED_UNDERLINE) {
            Underline::Dotted
        } else if flags.contains(Flags::DASHED_UNDERLINE) {
            Underline::Dashed
        } else if flags.contains(Flags::UNDERLINE) {
            Underline::Single
        } else {
            Underline::None
        };
        Self {
            bold: flags.contains(Flags::BOLD),
            italic: flags.contains(Flags::ITALIC),
            underline,
            strikeout: flags.contains(Flags::STRIKEOUT),
            wide: flags.contains(Flags::WIDE_CHAR),
        }
    }

    /// Nothing is drawn for a blank cell with these flags (no line through or under it).
    pub fn is_plain(&self) -> bool {
        self.underline == Underline::None && !self.strikeout
    }
}

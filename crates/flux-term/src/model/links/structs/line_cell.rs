use alacritty_terminal::index::Point;
use alacritty_terminal::term::cell::Hyperlink;

/// A character of a logical line and its cell.
pub(in crate::model::links) struct LineCell {
    pub(in crate::model::links) c: char,
    pub(in crate::model::links) point: Point,
    /// The character takes this cell and the next one.
    pub(in crate::model::links) wide: bool,
    pub(in crate::model::links) hyperlink: Option<Hyperlink>,
}

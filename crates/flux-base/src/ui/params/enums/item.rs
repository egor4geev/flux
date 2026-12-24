use gpui::AnyElement;

use crate::ui::params::{Line, ParamRow};

/// A part of a card, over or under the others.
pub enum Item {
    Param(Box<ParamRow>),
    Line(Box<Line>),
    /// The page's own.
    Any(AnyElement),
}

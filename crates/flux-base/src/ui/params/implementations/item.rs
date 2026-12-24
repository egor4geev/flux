use gpui::{AnyElement, IntoElement};

use crate::ui::params::{Corners, Item, Line, ParamRow};

impl Item {
    /// The row as it is drawn at its place in the card.
    pub(in crate::ui::params) fn cornered(self, corners: Corners) -> AnyElement {
        match self {
            Item::Param(mut row) => {
                row.corners = corners;
                row.into_any_element()
            }
            Item::Line(mut line) => {
                line.corners = corners;
                line.into_any_element()
            }
            Item::Any(element) => element,
        }
    }
}

impl From<ParamRow> for Item {
    fn from(row: ParamRow) -> Self {
        Item::Param(Box::new(row))
    }
}

impl From<Line> for Item {
    fn from(line: Line) -> Self {
        Item::Line(Box::new(line))
    }
}

impl From<AnyElement> for Item {
    fn from(element: AnyElement) -> Self {
        Item::Any(element)
    }
}

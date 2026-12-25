use crate::model::merge::{Pane, Side};

impl Pane {
    /// From left to right.
    pub const ALL: [Pane; 3] = [Pane::Left, Pane::Result, Pane::Right];

    /// The side the pane shows; `None` — the result.
    pub fn side(self) -> Option<Side> {
        match self {
            Pane::Left => Some(Side::Left),
            Pane::Result => None,
            Pane::Right => Some(Side::Right),
        }
    }
}

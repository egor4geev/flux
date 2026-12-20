use flux_agent::EntryId;

use crate::base::model::selection::Point;

/// The selection of a transcript: the message, where the mouse went down and where it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub entry: EntryId,
    pub anchor: Point,
    pub head: Point,
    /// The mouse is still down: moves extend the selection.
    pub dragging: bool,
}

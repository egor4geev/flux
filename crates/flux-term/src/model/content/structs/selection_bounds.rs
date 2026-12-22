use crate::model::content::GridPoint;

/// The selection in grid coordinates, `start` ≤ `end`, both inclusive. A block selection is a
/// rectangle: the same columns on every line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectionBounds {
    pub start: GridPoint,
    pub end: GridPoint,
    pub block: bool,
}

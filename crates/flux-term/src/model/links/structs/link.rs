use crate::model::content::GridPoint;
use crate::model::links::LinkTarget;

/// A link in the grid: its first and last cells (inclusive) and where it points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub start: GridPoint,
    pub end: GridPoint,
    pub target: LinkTarget,
}

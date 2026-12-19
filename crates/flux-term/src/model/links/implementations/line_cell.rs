use crate::model::content::GridPoint;
use crate::model::links::LineCell;

impl LineCell {
    pub(in crate::model::links) fn start(&self) -> GridPoint {
        GridPoint::new(self.point.line.0, self.point.column.0)
    }

    /// The last cell of the character: the right half of a wide one.
    pub(in crate::model::links) fn end(&self) -> GridPoint {
        GridPoint::new(
            self.point.line.0,
            self.point.column.0 + usize::from(self.wide),
        )
    }
}

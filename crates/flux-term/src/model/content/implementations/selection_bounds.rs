use crate::model::content::{GridPoint, SelectionBounds};

impl SelectionBounds {
    /// Whether the cell is selected.
    pub fn contains(&self, point: GridPoint) -> bool {
        if self.block {
            let left = self.start.column.min(self.end.column);
            let right = self.start.column.max(self.end.column);
            (self.start.line..=self.end.line).contains(&point.line)
                && (left..=right).contains(&point.column)
        } else {
            self.start <= point && point <= self.end
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_contains_cells_between_its_ends() {
        let selection = SelectionBounds {
            start: GridPoint::new(0, 5),
            end: GridPoint::new(2, 3),
            block: false,
        };
        assert!(!selection.contains(GridPoint::new(0, 4)));
        assert!(selection.contains(GridPoint::new(0, 5)));
        assert!(selection.contains(GridPoint::new(1, 0)));
        assert!(selection.contains(GridPoint::new(2, 3)));
        assert!(!selection.contains(GridPoint::new(2, 4)));
        let block = SelectionBounds {
            block: true,
            ..selection
        };
        assert!(block.contains(GridPoint::new(1, 4)));
        assert!(!block.contains(GridPoint::new(1, 0)));
    }
}

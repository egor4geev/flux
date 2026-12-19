//! Points of the grid between alacritty's form and the crate's.

use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::Term;

use crate::model::content::GridPoint;

pub(in crate::services::terminal) fn grid_point(point: Point) -> GridPoint {
    GridPoint::new(point.line.0, point.column.0)
}

/// A grid point limited to the existing lines and columns.
pub(in crate::services::terminal) fn clamp<T>(term: &Term<T>, point: GridPoint) -> Point {
    let line = point
        .line
        .clamp(term.topmost_line().0, term.bottommost_line().0);
    let column = point.column.min(term.last_column().0);
    Point::new(Line(line), Column(column))
}

use crate::model::content::GridPoint;

impl GridPoint {
    pub const fn new(line: i32, column: usize) -> Self {
        Self { line, column }
    }
}

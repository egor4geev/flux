use crate::model::content::Content;

impl Content {
    /// The grid line shown on a viewport row.
    pub fn grid_line(&self, row: usize) -> i32 {
        row as i32 - self.display_offset as i32
    }
}

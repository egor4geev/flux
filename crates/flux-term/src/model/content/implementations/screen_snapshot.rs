use crate::model::content::Content;

impl Content {
    /// The grid line shown on a viewport row.
    pub fn grid_line(&self, row: usize) -> i32 {
        row as i32 - self.display_offset as i32
    }

    /// The viewport row a grid line is shown on, if it is visible.
    pub fn viewport_row(&self, line: i32) -> Option<usize> {
        let row = line + self.display_offset as i32;
        (0..self.rows as i32).contains(&row).then_some(row as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::content::TermMode;

    #[test]
    fn viewport_rows_follow_the_scroll() {
        let content = Content {
            columns: 80,
            rows: 24,
            display_offset: 10,
            history_size: 100,
            cells: Vec::new(),
            cursor: None,
            selection: None,
            mode: TermMode::default(),
        };
        assert_eq!(content.grid_line(0), -10);
        assert_eq!(content.viewport_row(-10), Some(0));
        assert_eq!(content.viewport_row(13), Some(23));
        assert_eq!(content.viewport_row(14), None);
        assert_eq!(content.viewport_row(-11), None);
    }
}

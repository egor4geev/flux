use alacritty_terminal::event::WindowSize;
use alacritty_terminal::grid::Dimensions;

use crate::api::TermSize;

impl TermSize {
    pub(in crate::services::terminal) fn window_size(self) -> WindowSize {
        WindowSize {
            num_lines: self.rows,
            num_cols: self.columns,
            cell_width: self.cell_width,
            cell_height: self.cell_height,
        }
    }
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.rows).max(alacritty_terminal::term::MIN_SCREEN_LINES)
    }

    fn columns(&self) -> usize {
        usize::from(self.columns).max(alacritty_terminal::term::MIN_COLUMNS)
    }
}

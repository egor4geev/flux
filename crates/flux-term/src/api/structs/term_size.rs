/// The size of the terminal: the grid in cells and one cell in pixels (programs may ask for the
/// latter, and the kernel passes it on with the window size).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSize {
    pub columns: u16,
    pub rows: u16,
    pub cell_width: u16,
    pub cell_height: u16,
}

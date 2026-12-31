/// How to scroll to the primary cursor on the next render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Autoscroll {
    /// Keep the cursor in the viewport with a margin of a few lines: ordinary movement and editing.
    Fit,
    /// If the cursor line is not visible, put it in the middle of the viewport: jumping to a match,
    /// to a line, to a project search result.
    Center,
    /// Put the cursor line in the middle of the viewport even if it is visible: the project search
    /// preview.
    Middle,
    /// As `Center`, but to the line where the program being debugged stands: the cursor stays.
    Execution,
}

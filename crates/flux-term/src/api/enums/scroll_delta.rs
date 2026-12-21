/// Scrolling the view through the scrollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollDelta {
    /// Lines; positive is up, into the history.
    Lines(i32),
    PageUp,
    PageDown,
    Top,
    /// Back to the live screen.
    Bottom,
}

/// A window button on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowButton {
    Minimize,
    Maximize,
    /// Maximize of a maximized window: it comes back to its size.
    Restore,
    Close,
}

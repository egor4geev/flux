#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowMode {
    #[default]
    Windowed,
    /// Zoomed (the green button with ⌥, a double-click on the title bar); `x`… — the frame it
    /// goes back to.
    Maximized,
    Fullscreen,
}

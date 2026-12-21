/// Which mouse events the program asked to receive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MouseMode {
    /// The terminal handles the mouse itself (selection, scrolling).
    #[default]
    None,
    /// Presses and releases (DECSET 1000).
    Click,
    /// Also motion while a button is pressed (1002).
    Drag,
    /// All motion (1003).
    Motion,
}

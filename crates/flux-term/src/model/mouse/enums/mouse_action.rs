#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseAction {
    Press,
    Release,
    /// Motion; with `button` set — dragging with that button held.
    Move,
}

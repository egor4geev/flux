use crate::model::keys::Modifiers;
use crate::model::mouse::{MouseAction, MouseButton};

/// A mouse event at a cell of the viewport (0-based column and row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseEvent {
    pub button: Option<MouseButton>,
    pub action: MouseAction,
    pub column: usize,
    pub row: usize,
    pub modifiers: Modifiers,
}

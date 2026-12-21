//! The events of a text field (`base::input`), for its parent.

/// Field events, for the parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    /// The text changed: typing, paste, deletion, undo/redo, `set_text`.
    Changed,
}

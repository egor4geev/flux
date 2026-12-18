//! The events of an editor (`editor::view`), for those who observe it from outside.

use gpui::SharedString;

/// Editor events, for those who observe the editor from outside (the find bar, the window).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorEvent {
    /// The document text changed: an edit, paste, IME, undo, redo.
    Edited,
    /// The selections or the cursors moved (plugins hear of it; an edit moves them too).
    SelectionsChanged,
    /// The document was written to disk.
    Saved,
    /// Saving failed: the reason (the window tells it in a notification).
    SaveFailed(SharedString),
}

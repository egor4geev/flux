//! The editor view: connects a document from the core with the window, keyboard, mouse, and IME.

/// The structs, one per file.
mod structs {
    pub(super) mod editor;
    pub(super) mod sight;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    mod accessors;
    mod blinking;
    mod caret_rows;
    pub(super) mod editor;
    pub(super) mod editor_keys;
    mod sights;
    mod soft_wrap;
    pub(super) mod typing;
}

pub use implementations::editor_keys::AddCursorAbove;
pub use implementations::editor_keys::AddCursorBelow;
pub use implementations::editor_keys::Backspace;
pub use implementations::editor_keys::Cancel;
pub use implementations::editor_keys::Copy;
pub use implementations::editor_keys::Cut;
pub use implementations::editor_keys::Delete;
pub use implementations::editor_keys::DeleteLine;
pub use implementations::editor_keys::DeleteWordBackward;
pub use implementations::editor_keys::MoveDocumentEnd;
pub use implementations::editor_keys::MoveDocumentStart;
pub use implementations::editor_keys::MoveDown;
pub use implementations::editor_keys::MoveLeft;
pub use implementations::editor_keys::MoveLineEnd;
pub use implementations::editor_keys::MoveLineStart;
pub use implementations::editor_keys::MoveRight;
pub use implementations::editor_keys::MoveUp;
pub use implementations::editor_keys::MoveWordLeft;
pub use implementations::editor_keys::MoveWordRight;
pub use implementations::editor_keys::Newline;
pub use implementations::editor_keys::PageDown;
pub use implementations::editor_keys::PageUp;
pub use implementations::editor_keys::Paste;
pub use implementations::editor_keys::Redo;
pub use implementations::editor_keys::Save;
pub use implementations::editor_keys::SelectAll;
pub use implementations::editor_keys::SelectDocumentEnd;
pub use implementations::editor_keys::SelectDocumentStart;
pub use implementations::editor_keys::SelectDown;
pub use implementations::editor_keys::SelectLeft;
pub use implementations::editor_keys::SelectLineEnd;
pub use implementations::editor_keys::SelectLineStart;
pub use implementations::editor_keys::SelectRight;
pub use implementations::editor_keys::SelectUp;
pub use implementations::editor_keys::SelectWordLeft;
pub use implementations::editor_keys::SelectWordRight;
pub use implementations::editor_keys::Tab;
pub use implementations::editor_keys::ToggleBlockComment;
pub use implementations::editor_keys::ToggleLineComment;
pub use implementations::editor_keys::Undo;
pub use implementations::editor_keys::bind_keys;
pub use structs::editor::Editor;

use crate::model::view::{Autoscroll, Glide, SearchHighlights, StatusInfo, reloaded_position};
use crate::services::view::file_mtime;
use structs::sight::Sight;

pub use crate::api::EditorEvent;

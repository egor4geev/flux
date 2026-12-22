//! A single-line input field: the query in the command palette, in file search, and in the find and
//! replace bar.
//!
//! Text, selection, and undo come from `flux_core::Document`; movements and edits are core
//! functions, as in the editor: graphemes, words, and smart Home work the same way. The field
//! doesn't handle Enter, Esc, ↑/↓, and Tab; they bubble up to the parent (the picker list, the find
//! bar).

/// The structs, one per file.
mod structs {
    pub(super) mod input_element;
    pub(super) mod input_layout;
    pub(super) mod input_prepaint;
    pub(super) mod line_layout;
    pub(super) mod text_input;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod input_element;
    pub(super) mod input_keys;
    pub(super) mod line_layout;
    pub(super) mod line_text;
    pub(super) mod text_input;
}

pub use implementations::input_keys::Backspace;
pub use implementations::input_keys::Copy;
pub use implementations::input_keys::Cut;
pub use implementations::input_keys::Delete;
pub use implementations::input_keys::DeleteToLineStart;
pub use implementations::input_keys::DeleteWordBackward;
pub use implementations::input_keys::MoveLeft;
pub use implementations::input_keys::MoveLineEnd;
pub use implementations::input_keys::MoveLineStart;
pub use implementations::input_keys::MoveRight;
pub use implementations::input_keys::MoveWordLeft;
pub use implementations::input_keys::MoveWordRight;
pub use implementations::input_keys::Paste;
pub use implementations::input_keys::Redo;
pub use implementations::input_keys::SelectAll;
pub use implementations::input_keys::SelectLeft;
pub use implementations::input_keys::SelectLineEnd;
pub use implementations::input_keys::SelectLineStart;
pub use implementations::input_keys::SelectRight;
pub use implementations::input_keys::SelectWordLeft;
pub use implementations::input_keys::SelectWordRight;
pub use implementations::input_keys::Undo;
pub use implementations::input_keys::init;
pub use implementations::line_text::single_line;
pub use structs::text_input::TextInput;

use implementations::line_text::is_only_breaks;
use structs::input_element::InputElement;
use structs::input_layout::InputLayout;
use structs::input_prepaint::InputPrepaint;

pub use crate::api::InputEvent;

pub use structs::line_layout::LineLayout;

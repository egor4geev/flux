//! A multi-line text field that wraps long lines and grows with its text up to a number of rows,
//! then scrolls: the Claude message. Text, selection and undo come from `flux_core::Document`;
//! movements and edits are the core's, as in the editor and the single-line field
//! ([`crate::base::input::TextInput`]); IME through `EntityInputHandler`.
//!
//! The field doesn't handle ↵: it bubbles up to the parent (the composer sends). ⇧↵ and ⌥↵ start a
//! new line. ↑ and ↓ move between the rows as they are drawn (a wrapped line has several). While
//! the parent shows a list for the text at the caret ([`PromptInput::set_menu_open`]: mentions,
//! commands), ↑ ↓ ↵ ⇥ Esc become the `Menu*` actions, which bubble up to the parent.
//!
//! The geometry of the drawn rows ([`Geometry`]) is plain data built from gpui's shaped lines each
//! frame: the caret, the mouse, the selection and ↑/↓ use it, and the tests check it without gpui.
//!
//! The parent may style the text as it is typed ([`PromptInput::set_styling`]: a plugin
//! conversation's Markdown — bold, italic, code, links): the stretches are computed again only
//! when the text changed, and the rows are shaped with them, so the caret, the selection, the
//! mouse and the wrapping follow the styled text. The styling's marks (`**`, `[`, `](address)`)
//! are hidden, as the messengers' fields show formatting ([`conceal`](crate::base::ui::prompt_input::conceal)): the document stays the
//! Markdown, the rows are shaped from the shown characters (a hidden mark takes no room), the
//! motions, ⌫ ⌦, the mouse, copy and paste work on what is shown, and the caret never stops
//! between marks. Claude's field has none.

/// The structs, one per file.
mod structs {
    pub(super) mod drawn_line;
    pub(super) mod geometry;
    pub(super) mod look;
    pub(super) mod prompt_element;
    pub(super) mod prompt_input;
    pub(super) mod prompt_layout;
    pub(super) mod prompt_prepaint;
    pub(super) mod row;
    pub(super) mod shaped_line;
    pub(super) mod stretches;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod geometry;
    pub(super) mod prompt_element;
    pub(super) mod prompt_input;
    pub(super) mod prompt_keys;
    pub(super) mod stretches;
    pub(super) mod text_cleanup;
}

pub use implementations::prompt_input::LINE_HEIGHT;
pub use implementations::prompt_input::Styling;
pub use implementations::prompt_input::TEXT_SIZE;
pub use implementations::prompt_keys::Backspace;
pub use implementations::prompt_keys::Copy;
pub use implementations::prompt_keys::Cut;
pub use implementations::prompt_keys::Delete;
pub use implementations::prompt_keys::DeleteToLineStart;
pub use implementations::prompt_keys::DeleteWordBackward;
pub use implementations::prompt_keys::InsertNewline;
pub use implementations::prompt_keys::MenuAccept;
pub use implementations::prompt_keys::MenuDismiss;
pub use implementations::prompt_keys::MenuNext;
pub use implementations::prompt_keys::MenuPrevious;
pub use implementations::prompt_keys::MoveDown;
pub use implementations::prompt_keys::MoveLeft;
pub use implementations::prompt_keys::MoveLineEnd;
pub use implementations::prompt_keys::MoveLineStart;
pub use implementations::prompt_keys::MoveRight;
pub use implementations::prompt_keys::MoveToEnd;
pub use implementations::prompt_keys::MoveToStart;
pub use implementations::prompt_keys::MoveUp;
pub use implementations::prompt_keys::MoveWordLeft;
pub use implementations::prompt_keys::MoveWordRight;
pub use implementations::prompt_keys::Paste;
pub use implementations::prompt_keys::Redo;
pub use implementations::prompt_keys::SelectAll;
pub use implementations::prompt_keys::SelectDown;
pub use implementations::prompt_keys::SelectLeft;
pub use implementations::prompt_keys::SelectLineEnd;
pub use implementations::prompt_keys::SelectLineStart;
pub use implementations::prompt_keys::SelectRight;
pub use implementations::prompt_keys::SelectToEnd;
pub use implementations::prompt_keys::SelectToStart;
pub use implementations::prompt_keys::SelectUp;
pub use implementations::prompt_keys::SelectWordLeft;
pub use implementations::prompt_keys::SelectWordRight;
pub use implementations::prompt_keys::Undo;
pub use implementations::prompt_keys::init;
pub use implementations::text_cleanup::normalize;
pub use structs::look::Look;
pub use structs::prompt_input::PromptInput;

use implementations::prompt_keys::CONTEXT;
use implementations::text_cleanup::is_only_breaks;
use structs::drawn_line::DrawnLine;
use structs::geometry::Geometry;
use structs::prompt_element::PromptElement;
use structs::prompt_layout::PromptLayout;
use structs::prompt_prepaint::PromptPrepaint;
use structs::row::Row;
use structs::shaped_line::ShapedLine;
use structs::stretches::Stretches;

//! Selecting the text of a message in the Claude chat with the mouse, and copying it (⌘C): Claude's
//! answers — paragraphs, headings, list items, quotes, table cells, code blocks — and the user's
//! own messages (the author, after 10.8: "can't copy part of the answer").
//!
//! A selection lives in one message (an entry). Its ends are [`Point`]s: a text of the message (the
//! texts in the order they are drawn) and a byte in it. While the message is drawn, every text
//! takes its index from [`Collect`], gets the selected stretch on a background and, once laid out,
//! leaves its layout in the transcript's [`Drawn`] store; the mouse finds its point in those
//! layouts. The list draws only the messages in view, so nothing else is kept.

/// The structs, one per file.
mod structs {
    pub(super) mod collect;
    pub(super) mod part;
    pub(super) mod point;
    pub(super) mod registered;
    pub(super) mod selection;
    pub(super) mod text;
    pub(super) mod texts;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod collect;
    pub(super) mod drawn_texts;
    pub(super) mod mouse_selection;
    pub(super) mod registered;
    pub(super) mod selection;
    pub(super) mod selection_keys;
}

pub use implementations::drawn_texts::Drawn;
pub use implementations::drawn_texts::prune;
pub use implementations::drawn_texts::range_in;
pub use implementations::mouse_selection::drag_listener;
pub use implementations::mouse_selection::in_text_rows;
pub use implementations::mouse_selection::mouse_down;
pub use implementations::mouse_selection::point_at;
pub use implementations::mouse_selection::text_at;
pub use implementations::mouse_selection::word_at;
pub use implementations::selection_keys::actions;
pub use implementations::selection_keys::init;
pub use structs::collect::Collect;
pub use structs::point::Point;
pub use structs::selection::Selection;
pub use structs::text::Text;
pub use structs::texts::Texts;

use implementations::drawn_texts::paint;
use structs::part::Part;
use structs::registered::Registered;

pub(crate) use crate::base::api::Joint;

//! What pops up at a place in the text: where the place is on screen, and the card the lists at the
//! caret share (completion, context actions, usages) — its rows, its note, documentation and code
//! with syntax colors.

/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod card;
    pub(super) mod documentation;
    pub(super) mod form;
    pub(super) mod text_anchor;
}

pub(in crate::ui) use implementations::card::{
    CARD_PADDING, ROW_HEIGHT, ROW_PADDING, card, note, row,
};
pub(in crate::ui) use implementations::documentation::documentation;
pub use implementations::form::{FIELD_TEXT_INSET, FORM_HEIGHT};
pub(in crate::ui) use implementations::form::{field, form};
pub use implementations::text_anchor::anchor;

use crate::model::completion::{Item, Origin};

/// An answer: the items, and the text their edits refer to.
pub struct ItemList {
    pub(crate) id: u64,
    pub(crate) items: Vec<Item>,
    /// Typing should ask again: the list is not complete.
    pub(crate) incomplete: bool,
    pub(crate) origin: Origin,
}

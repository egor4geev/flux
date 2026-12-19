use crate::editor::model::completion::{Item, Origin};

/// An answer: the items, and the text their edits refer to.
pub(in crate::editor) struct ItemList {
    pub(in crate::editor) id: u64,
    pub(in crate::editor) items: Vec<Item>,
    /// Typing should ask again: the list is not complete.
    pub(in crate::editor) incomplete: bool,
    pub(in crate::editor) origin: Origin,
}

use crate::editor::ui::completion::{Item, Origin};

/// An answer: the items, and the text their edits refer to.
pub(in crate::editor::ui::completion) struct ItemList {
    pub(in crate::editor::ui::completion) id: u64,
    pub(in crate::editor::ui::completion) items: Vec<Item>,
    /// Typing should ask again: the list is not complete.
    pub(in crate::editor::ui::completion) incomplete: bool,
    pub(in crate::editor::ui::completion) origin: Origin,
}

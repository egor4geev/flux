use ropey::Rope;

use crate::model::transaction::{Change, ChangeSet, Transaction};
use crate::selection::Selection;

impl Transaction {
    pub fn new(changes: ChangeSet) -> Self {
        Self {
            changes,
            selection: None,
        }
    }

    pub fn change(text: &Rope, changes: impl IntoIterator<Item = Change>) -> Self {
        Self::new(ChangeSet::from_changes(text.len_chars(), changes))
    }

    pub fn with_selection(mut self, selection: Selection) -> Self {
        self.selection = Some(selection);
        self
    }
}

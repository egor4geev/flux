//! The text and changes a document reports to its observers.

use ropey::Rope;

use crate::ChangeSet;

/// A change to the document text, for those who watch the text from the outside (syntax
/// highlighting, LSP in the future): `changes` applied to `old_text` gives the text after the
/// change.
#[derive(Debug, Clone)]
pub struct TextChange {
    /// The text before the change (a clone of the rope, O(1)).
    pub old_text: Rope,
    pub changes: ChangeSet,
}

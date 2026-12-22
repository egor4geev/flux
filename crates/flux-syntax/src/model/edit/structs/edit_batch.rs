use tree_sitter::InputEdit;

/// Tree edits for a single [`ChangeSet`].
pub(crate) struct EditBatch {
    /// In ascending order of position, in old-text coordinates. Apply to the tree in reverse order.
    pub edits: Vec<InputEdit>,
    /// The number of `\n` in the new text.
    pub newlines: usize,
}

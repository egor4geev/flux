use tree_sitter::{InputEdit, Tree};

pub(in crate::model::syntax) fn apply_edits(tree: &mut Tree, edits: &[InputEdit]) {
    for edit in edits.iter().rev() {
        tree.edit(edit);
    }
}

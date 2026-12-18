use std::collections::BTreeMap;

/// A directory of the tree being built: subdirectories and files (indexes into the paths).
#[derive(Default)]
pub(in crate::git::ui::commit::details) struct Node {
    pub(in crate::git::ui::commit::details) dirs: BTreeMap<String, Node>,
    pub(in crate::git::ui::commit::details) files: Vec<usize>,
}

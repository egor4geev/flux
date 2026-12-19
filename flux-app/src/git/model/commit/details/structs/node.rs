use std::collections::BTreeMap;

/// A directory of the tree being built: subdirectories and files (indexes into the paths).
#[derive(Default)]
pub(in crate::git) struct Node {
    pub(in crate::git) dirs: BTreeMap<String, Node>,
    pub(in crate::git) files: Vec<usize>,
}

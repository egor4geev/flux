use std::collections::BTreeMap;

/// A directory of the tree being built: subdirectories and files (indexes into the paths).
#[derive(Default)]
pub(crate) struct Node {
    pub(crate) dirs: BTreeMap<String, Node>,
    pub(crate) files: Vec<usize>,
}

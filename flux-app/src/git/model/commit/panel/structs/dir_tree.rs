use std::collections::BTreeMap;

/// The directories of a group's files.
#[derive(Default)]
pub(in crate::git::model::commit::panel) struct DirTree {
    pub(in crate::git::model::commit::panel) dirs: BTreeMap<String, DirTree>,
    /// Files directly inside, as indices into the change list.
    pub(in crate::git::model::commit::panel) files: Vec<usize>,
}

use std::collections::BTreeMap;

use crate::git::ui::branches::popup::BranchRow;

/// Folders of a tree by prefix.
#[derive(Default)]
pub(in crate::git::ui::branches::popup) struct Dir {
    pub(in crate::git::ui::branches::popup) dirs: BTreeMap<String, Dir>,
    /// Branches directly inside: their last part, and the branch.
    pub(in crate::git::ui::branches::popup) leaves: Vec<(String, BranchRow)>,
}

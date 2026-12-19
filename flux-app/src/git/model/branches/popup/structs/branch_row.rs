use flux_git::RefKind;

use crate::git::model::branches::popup::Section;

/// A branch or a tag in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BranchRow {
    pub repo: usize,
    pub section: Section,
    pub kind: RefKind,
    /// "feature/x", "origin/feature/x", "v1.0".
    pub name: String,
    pub current: bool,
    pub favorite: bool,
    /// Commits to push and to pull (a local branch with an upstream).
    pub ahead: u32,
    pub behind: u32,
    pub upstream: Option<String>,
}

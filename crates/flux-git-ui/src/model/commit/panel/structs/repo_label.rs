/// A repository for the tree: its folder name and branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RepoLabel {
    pub name: String,
    pub branch: Option<String>,
}

use crate::model::branches::popup::{BranchRow, Section, TopAction};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowKind {
    Action(TopAction),
    /// "New Branch 'query'…": the query is a branch name nothing has yet.
    CreateNamed(String),
    Repo {
        repo: usize,
        branch: Option<String>,
    },
    Section {
        repo: usize,
        section: Section,
        count: usize,
    },
    /// Branches with a common prefix (`feature`), or a remote's branches (`origin`).
    Folder {
        repo: usize,
        section: Section,
        path: String,
        /// The branches under it, at any depth.
        count: usize,
    },
    Branch(BranchRow),
    /// A quiet line in place of rows: nothing matches.
    Note(String),
}

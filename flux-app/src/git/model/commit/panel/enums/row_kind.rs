use crate::git::model::commit::panel::GroupKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RowKind {
    Repo {
        name: String,
        branch: Option<String>,
    },
    Group(GroupKind),
    /// A directory (single-child chains are joined: `src/app/ui`).
    Dir {
        label: String,
    },
    /// A file: its name and, in the flat view, its directory.
    File {
        name: String,
        detail: Option<String>,
    },
}

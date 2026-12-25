use flux_git::RefKind;

/// A row of the tree of branches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BranchRow {
    All,
    /// HEAD isn't on a branch: its history has a row of its own.
    Head,
    /// Local branches, those of a remote, tags; `key` tells the sections apart.
    Section {
        key: String,
        title: String,
        count: usize,
        open: bool,
    },
    Ref {
        /// As git knows it: "origin/main".
        name: String,
        /// As its section shows it: "main".
        label: String,
        kind: RefKind,
        current: bool,
    },
}

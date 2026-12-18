/// A row of the files tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git::ui::commit::details) enum Row {
    /// A directory (a chain of single directories is one row: `src/app/ui`).
    Dir {
        path: String,
        label: String,
        depth: usize,
        expanded: bool,
    },
    File {
        index: usize,
        depth: usize,
    },
}

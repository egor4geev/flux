use crate::git::Change;

/// A row of the dialog: a repository's header (with several), or a conflicted file.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::git::ui::conflicts) enum Row {
    Repo(usize),
    File(Change),
}

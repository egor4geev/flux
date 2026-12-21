use crate::Change;

/// A row of the dialog: a repository's header (with several), or a conflicted file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Row {
    Repo(usize),
    File(Change),
}

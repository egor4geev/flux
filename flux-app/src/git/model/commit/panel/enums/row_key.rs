use std::hash::Hash;
use std::path::PathBuf;

use crate::git::model::commit::panel::GroupKind;

/// What a row is, kept across refreshes: the selection and the collapsed nodes follow it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RowKey {
    Repo(usize),
    Group(usize, GroupKind),
    /// A directory of a group, by its path relative to the repository.
    Dir(usize, GroupKind, String),
    File(PathBuf),
}

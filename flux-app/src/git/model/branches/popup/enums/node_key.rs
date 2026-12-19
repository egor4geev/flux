use crate::git::model::branches::popup::Section;

/// A node that opens and closes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum NodeKey {
    Repo(usize),
    Section(usize, Section),
    Folder(usize, Section, String),
}

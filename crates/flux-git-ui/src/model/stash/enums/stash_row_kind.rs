use flux_git::{FileChange, Stash};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StashRowKind {
    Repo { name: String, count: usize },
    Stash(Stash),
    File(FileChange),
    Note(String),
}

use flux_git::FileChange;

/// The files of a stash, once asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StashFiles {
    Loading,
    Loaded(Vec<FileChange>),
    Failed(String),
}

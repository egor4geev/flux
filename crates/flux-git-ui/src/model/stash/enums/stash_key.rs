/// What a row is, kept across refreshes: the selection follows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum StashKey {
    Repo(usize),
    /// A stash, by its repository and commit.
    Stash(usize, String),
    /// A file of a stash: the repository, the stash's commit, the path (relative).
    File(usize, String, String),
    /// A line in place of a stash's files: reading, none, an error.
    Note(usize, String),
}

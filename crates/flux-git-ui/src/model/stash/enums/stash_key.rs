/// What a row is, kept across refreshes: the selection follows it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum StashKey {
    Repo(usize),
    /// A stash, by its repository and commit.
    Stash(usize, String),
}

use flux_git::Stash;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StashRowKind {
    Repo { name: String, count: usize },
    Stash(Stash),
}

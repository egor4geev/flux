use crate::model::stash::{StashKey, StashRow};

impl StashRow {
    /// The repository of the row.
    pub(crate) fn repo(&self) -> usize {
        match &self.key {
            StashKey::Repo(repo) | StashKey::Stash(repo, _) => *repo,
        }
    }
}

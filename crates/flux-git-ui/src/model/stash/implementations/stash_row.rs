use crate::model::stash::{StashKey, StashRow, StashRowKind};

impl StashRow {
    pub(crate) fn expandable(&self) -> bool {
        matches!(
            self.kind,
            StashRowKind::Repo { .. } | StashRowKind::Stash(_)
        )
    }

    /// The repository of the row.
    pub(crate) fn repo(&self) -> usize {
        match &self.key {
            StashKey::Repo(repo)
            | StashKey::Stash(repo, _)
            | StashKey::File(repo, _, _)
            | StashKey::Note(repo, _) => *repo,
        }
    }
}

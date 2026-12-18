use crate::git::ui::stash::{StashKey, StashRow, StashRowKind};

impl StashRow {
    pub(in crate::git::ui::stash) fn expandable(&self) -> bool {
        matches!(
            self.kind,
            StashRowKind::Repo { .. } | StashRowKind::Stash(_)
        )
    }

    /// The repository of the row.
    pub(in crate::git::ui::stash) fn repo(&self) -> usize {
        match &self.key {
            StashKey::Repo(repo)
            | StashKey::Stash(repo, _)
            | StashKey::File(repo, _, _)
            | StashKey::Note(repo, _) => *repo,
        }
    }
}

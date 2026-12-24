use flux_git::{FileStatus, RepoState};

use crate::model::vcs_menu::{Available, Facts};

impl Available {
    pub(crate) fn of(facts: &Facts) -> Self {
        let status = facts.file_status;
        // A new file has no history yet.
        let history = facts.file_in_repo
            && !matches!(status, Some(FileStatus::Untracked | FileStatus::Added));
        Self {
            repo: facts.has_repo,
            branch: facts.has_repo && facts.on_branch,
            changes: facts.has_repo && facts.has_changes,
            resolve: facts.has_conflicts,
            proceed: !facts.has_conflicts && facts.operation().is_some(),
            diff: status.is_some(),
            rollback: status.is_some_and(|status| status != FileStatus::Untracked),
            history,
            selection_history: history && facts.has_selection,
        }
    }
}

impl Facts {
    /// The operation the menu concludes or undoes. A rebase goes first: it alone can skip a commit.
    pub(crate) fn operation(&self) -> Option<RepoState> {
        [
            RepoState::Rebasing,
            RepoState::Merging,
            RepoState::CherryPicking,
            RepoState::Reverting,
        ]
        .into_iter()
        .find(|state| self.operations.contains(state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn working() -> Facts {
        Facts {
            has_repo: true,
            on_branch: true,
            ..Facts::default()
        }
    }

    #[test]
    fn without_a_repository_nothing_applies() {
        assert_eq!(Available::of(&Facts::default()), Available::default());
    }

    #[test]
    fn a_detached_head_has_nothing_to_push_or_update() {
        let detached = Facts {
            on_branch: false,
            ..working()
        };
        let available = Available::of(&detached);
        assert!(available.repo && !available.branch);
        assert!(Available::of(&working()).branch);
    }

    #[test]
    fn the_file_entries_follow_the_active_file() {
        let of = |status| {
            Available::of(&Facts {
                file_in_repo: true,
                file_status: status,
                has_selection: true,
                ..working()
            })
        };
        let clean = of(None);
        assert!(!clean.diff && !clean.rollback && clean.history && clean.selection_history);
        let modified = of(Some(FileStatus::Modified));
        assert!(modified.diff && modified.rollback && modified.history);
        let new = of(Some(FileStatus::Untracked));
        assert!(new.diff && !new.rollback && !new.history && !new.selection_history);
        assert!(of(Some(FileStatus::Added)).rollback);
    }

    #[test]
    fn an_operation_goes_on_after_its_conflicts() {
        let facts = |has_conflicts| Facts {
            has_conflicts,
            operations: vec![RepoState::Merging, RepoState::Rebasing],
            ..working()
        };
        assert_eq!(facts(true).operation(), Some(RepoState::Rebasing));
        assert!(!Available::of(&facts(true)).proceed && Available::of(&facts(true)).resolve);
        assert!(Available::of(&facts(false)).proceed);
        assert!(!Available::of(&working()).proceed);
    }
}

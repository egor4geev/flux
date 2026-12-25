//! How the sides are called: by the operation in progress.

use flux_git::{ConflictKind, RepoState};

use flux_base::i18n::{tr, trf};

/// The words for the sides, the left one and the right one: in a rebase the left side (stage 2) is the upstream and the
/// right one the commit being replayed; after an unstash, the working copy and the stash.
pub fn side_labels(state: RepoState) -> [&'static str; 2] {
    match state {
        RepoState::Rebasing => [tr("Upstream"), tr("Current")],
        RepoState::Normal | RepoState::Bisecting => [tr("Yours"), tr("Stash")],
        RepoState::Merging | RepoState::CherryPicking | RepoState::Reverting => {
            [tr("Yours"), tr("Theirs")]
        }
    }
}

/// What stands beside the words: the branches or the commits, as the store names them (`ours`, `theirs`).
pub fn side_names(state: RepoState, (ours, theirs): (String, String)) -> [String; 2] {
    match state {
        // The store has no name for a stash that is already in the working copy.
        RepoState::Normal | RepoState::Bisecting => [tr("Working copy").to_string(), String::new()],
        // A revert brings the files back to what they were before the commit.
        RepoState::Reverting => [ours, trf("before {0}", &[&theirs])],
        _ => [ours, theirs],
    }
}

/// What a file one side deleted (or both) says instead of the panes; `None` — both sides have it.
pub fn one_sided(kind: ConflictKind) -> Option<&'static str> {
    match kind {
        ConflictKind::DeletedByUs => Some("Deleted on the left side, changed on the right one"),
        ConflictKind::DeletedByThem => Some("Changed on the left side, deleted on the right one"),
        ConflictKind::BothDeleted => Some("Deleted on both sides"),
        ConflictKind::AddedByUs => Some("Only the left side has the file"),
        ConflictKind::AddedByThem => Some("Only the right side has the file"),
        ConflictKind::BothModified | ConflictKind::BothAdded => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sides_are_called_by_the_operation() {
        let named = |state, ours: &str, theirs: &str| {
            (
                side_labels(state),
                side_names(state, (ours.into(), theirs.into())),
            )
        };
        let (labels, names) = named(RepoState::Merging, "main", "feature/x");
        assert_eq!(labels, ["Yours", "Theirs"]);
        assert_eq!(names, ["main", "feature/x"]);
        let (labels, names) = named(RepoState::Rebasing, "origin/main", "main · a1b2c3d");
        assert_eq!(labels, ["Upstream", "Current"]);
        assert_eq!(names, ["origin/main", "main · a1b2c3d"]);
        let (_, names) = named(RepoState::Reverting, "main", "a1b2c3d");
        assert_eq!(names, ["main", "before a1b2c3d"]);
        let (labels, names) = named(RepoState::Normal, "main", "Stash");
        assert_eq!(labels, ["Yours", "Stash"]);
        assert_eq!(names, ["Working copy", ""]);
        assert_eq!(side_labels(RepoState::CherryPicking), ["Yours", "Theirs"]);
    }

    #[test]
    fn only_a_file_both_sides_have_is_merged() {
        use ConflictKind::*;
        assert!(
            [BothModified, BothAdded]
                .map(one_sided)
                .iter()
                .all(Option::is_none)
        );
        let whole = [
            DeletedByUs,
            DeletedByThem,
            BothDeleted,
            AddedByUs,
            AddedByThem,
        ];
        assert!(whole.map(one_sided).iter().all(Option::is_some));
    }
}

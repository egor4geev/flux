//! The panes' captions, named by the operation.

use flux_git::{ConflictKind, RepoState};

use crate::i18n::tr;

/// The captions of the sides: what each one is in the operation in progress — in a rebase the left
/// side (stage 2) is the upstream and the right one the commit being replayed.
pub(crate) fn captions(state: RepoState, ours: &str, theirs: &str) -> (String, String) {
    let named = |label: &str, name: &str| {
        if name.is_empty() {
            label.to_string()
        } else {
            format!("{label} · {name}")
        }
    };
    match state {
        RepoState::Merging => (named(tr("Yours"), ours), named(tr("Theirs"), theirs)),
        RepoState::Rebasing => (named(tr("Upstream"), ours), named(tr("Yours"), theirs)),
        RepoState::CherryPicking => (
            named(tr("Yours"), ours),
            named(tr("Cherry-picking"), theirs),
        ),
        RepoState::Reverting => (named(tr("Yours"), ours), named(tr("Reverting"), theirs)),
        // An unstash that conflicted.
        RepoState::Normal | RepoState::Bisecting => {
            (named(tr("Current"), ours), tr("Stash").to_string())
        }
    }
}

/// What a file one side deleted (or both) says instead of the panes; `None` — both sides have it.
pub(crate) fn one_sided(kind: ConflictKind) -> Option<&'static str> {
    match kind {
        ConflictKind::DeletedByUs => Some("Deleted on the left side, changed on the right one"),
        ConflictKind::DeletedByThem => Some("Changed on the left side, deleted on the right one"),
        ConflictKind::BothDeleted => Some("Deleted on both sides"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_name_the_sides_by_the_operation() {
        assert_eq!(
            captions(RepoState::Merging, "main", "feature/x"),
            ("Yours · main".into(), "Theirs · feature/x".into())
        );
        assert_eq!(
            captions(RepoState::Rebasing, "origin/main", "main · a1b2c3d"),
            (
                "Upstream · origin/main".into(),
                "Yours · main · a1b2c3d".into()
            )
        );
        assert_eq!(
            captions(RepoState::Normal, "main", "Stash"),
            ("Current · main".into(), "Stash".into())
        );
        assert_eq!(one_sided(ConflictKind::BothModified), None);
        assert!(one_sided(ConflictKind::DeletedByThem).is_some());
    }
}

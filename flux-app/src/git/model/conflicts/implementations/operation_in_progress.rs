//! The operation in progress without a window: what it is, how its sides are called and what each
//! did to a file, which files the merge tool takes, the files from the dialog, the conflicts left.

use flux_git::{ConflictKind, RepoState};
use gpui::{App, Entity};

use crate::git::GitStore;
use crate::git::model::conflicts::FromDialog;
use crate::i18n::{tr, trf};

/// What the operation in progress is, for the dialog and messages: "Merging feature/x into main",
/// "Rebasing main onto origin/main · 2/5"; an unstash that conflicted — "Unstash conflicts".
pub(crate) fn describe(git: &GitStore, repo: usize) -> String {
    let operation = git.operation(repo);
    let (ours, theirs) = git.conflict_sides(repo);
    match operation.state {
        RepoState::Merging => trf("Merging {0} into {1}", &[&theirs, &ours]),
        RepoState::Rebasing => {
            let branch = operation
                .rebase_branch
                .clone()
                .unwrap_or_else(|| tr("HEAD").to_string());
            let text = trf("Rebasing {0} onto {1}", &[&branch, &ours]);
            match operation.step {
                Some((step, total)) => format!("{text} · {step}/{total}"),
                None => text,
            }
        }
        RepoState::CherryPicking => trf("Cherry-picking {0}", &[&theirs]),
        RepoState::Reverting => trf("Reverting {0}", &[&theirs]),
        RepoState::Normal | RepoState::Bisecting => tr("Unstash conflicts").to_string(),
    }
}

/// How the sides are called in a state: (ours, theirs) for the columns, and the buttons that take
/// them.
pub(crate) fn side_names(state: RepoState) -> [&'static str; 4] {
    match state {
        RepoState::Rebasing => [
            tr("Upstream"),
            tr("Yours"),
            tr("Accept Upstream"),
            tr("Accept Yours"),
        ],
        RepoState::Normal | RepoState::Bisecting => [
            tr("Current"),
            tr("Stash"),
            tr("Accept Current"),
            tr("Accept Stash"),
        ],
        RepoState::Merging | RepoState::CherryPicking | RepoState::Reverting => [
            tr("Yours"),
            tr("Theirs"),
            tr("Accept Yours"),
            tr("Accept Theirs"),
        ],
    }
}

/// What each side did to a conflicted file: (ours, theirs).
pub(crate) fn side_changes(kind: Option<ConflictKind>) -> (&'static str, &'static str) {
    match kind {
        None | Some(ConflictKind::BothModified) => (tr("Modified"), tr("Modified")),
        Some(ConflictKind::BothAdded) => (tr("Added"), tr("Added")),
        Some(ConflictKind::AddedByUs) => (tr("Added"), tr("Modified")),
        Some(ConflictKind::AddedByThem) => (tr("Modified"), tr("Added")),
        Some(ConflictKind::DeletedByUs) => (tr("Deleted"), tr("Modified")),
        Some(ConflictKind::DeletedByThem) => (tr("Modified"), tr("Deleted")),
        Some(ConflictKind::BothDeleted) => (tr("Deleted"), tr("Deleted")),
    }
}

/// Whether the merge tool can take a file: both sides have text (one that deletes it can only be
/// taken whole).
pub(crate) fn mergeable(kind: Option<ConflictKind>) -> bool {
    !matches!(
        kind,
        Some(ConflictKind::DeletedByUs | ConflictKind::DeletedByThem | ConflictKind::BothDeleted)
    )
}

/// Whether the dialog opened the merge tool of `path` (it should come back once the file is
/// resolved); the mark goes either way.
pub(crate) fn opened_from_dialog(path: &std::path::Path, cx: &mut App) -> bool {
    cx.try_global::<FromDialog>().is_some() && cx.global_mut::<FromDialog>().0.remove(path)
}

/// How many conflicts of a repository are left once `resolved` (relative paths) are.
pub(crate) fn remaining_after(
    git: &Entity<GitStore>,
    repo: usize,
    resolved: &[String],
    cx: &App,
) -> usize {
    git.read(cx)
        .conflicts()
        .iter()
        .filter(|change| change.repo == repo && !resolved.contains(&change.relative))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_are_named_by_what_they_are() {
        assert_eq!(side_names(RepoState::Merging)[..2], ["Yours", "Theirs"]);
        // In a rebase git's "ours" is the upstream, "theirs" the commit being replayed.
        assert_eq!(side_names(RepoState::Rebasing)[..2], ["Upstream", "Yours"]);
        assert_eq!(side_names(RepoState::Normal)[..2], ["Current", "Stash"]);
        assert_eq!(
            side_changes(Some(ConflictKind::DeletedByThem)),
            ("Modified", "Deleted")
        );
        assert_eq!(side_changes(None), ("Modified", "Modified"));
    }

    #[test]
    fn only_files_both_sides_have_go_to_the_merge_tool() {
        assert!(mergeable(Some(ConflictKind::BothModified)));
        assert!(mergeable(Some(ConflictKind::BothAdded)));
        assert!(mergeable(None));
        assert!(!mergeable(Some(ConflictKind::DeletedByUs)));
        assert!(!mergeable(Some(ConflictKind::DeletedByThem)));
        assert!(!mergeable(Some(ConflictKind::BothDeleted)));
    }
}
